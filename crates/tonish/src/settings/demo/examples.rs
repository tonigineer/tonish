use engine::Side;

use crate::changes::Value;
use crate::config::Config;
use crate::hang::Edges;
use crate::looks::Look;
use crate::motion::smoothstep;
use crate::panel::bar_edges;
use crate::settings::pages::{Control, Row};

/// How a demo goes through its setting's examples.
#[derive(Clone, Copy, Debug)]
pub(super) enum Style {
    /// From the user's value to the far end, to the near end and back, a
    /// rest at each: for a size, whose every value looks different.
    Glide,
    /// One example this many seconds, round and round: for a motion, which
    /// needs its time to show, and for a choice.
    Loops(f32),
}

/// What a demo shows at one moment: the value, whether it is the user's,
/// and how many seconds into its example it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Moment {
    pub(super) value: Value,
    pub(super) yours: bool,
    pub(super) phase: f32,
}

/// A setting's examples, as a demo goes through them.
#[derive(Debug)]
pub(super) struct Examples {
    pub(super) style: Style,
    pub(super) values: Vec<Value>,
    /// On a slider's scale, where a bar's length of 0 is the monitor's.
    pub(super) yours: Value,
    pub(super) range: Option<(f32, f32)>,
}

/// A glide rests on the user's value this long, and this long at each end,
/// and takes this long for all of its way, and a little for none of it.
const REST_YOURS: f32 = 1.2;
const REST_END: f32 = 0.6;
const GLIDE_ALL: f32 = 2.2;

impl Examples {
    pub(super) fn new(row: &Row, config: &Config, screen: (f32, f32), style: Style) -> Self {
        let yours = (row.get)(config);
        let (yours, range, values) = match row.control {
            Control::Slider(s) => {
                let mut s = s.on(screen, config.bar.orientation);
                // Past what the bar has room for, a corner looks no
                // different, and the demo would stand still.
                if let Some(most) = most(row.path, config) {
                    s.max = s.max.min(most.max(s.min + s.step));
                }
                let mine = s.value(yours.number()).min(s.max);
                let span = s.max - s.min;
                let step = |v: f32| ((v / s.step).round() * s.step).clamp(s.min, s.max);
                let mut vs = vec![step(s.min + 0.12 * span), mine, step(s.max - 0.12 * span)];
                vs.sort_by(f32::total_cmp);
                vs.dedup_by(|a, b| (*a - *b).abs() < 0.04 * span);
                // Near another, the user's takes its place.
                if !vs.iter().any(|v| (v - mine).abs() < 1e-4)
                    && let Some(near) = (0..vs.len())
                        .min_by(|&a, &b| (vs[a] - mine).abs().total_cmp(&(vs[b] - mine).abs()))
                {
                    vs[near] = mine;
                }
                let values = vs.into_iter().map(Value::Number).collect();
                (Value::Number(mine), Some((s.min, s.max)), values)
            }
            // Moved by dragging, which no animation shows.
            Control::Widgets(_) => (yours.clone(), None, vec![yours]),
            // The user's scheme, then a few of the others: all of them would
            // take the animation minutes to go through.
            Control::Scheme => {
                let mut values = vec![yours.clone()];
                for s in crate::theme::schemes::all().iter().take(7) {
                    let v = Value::Text(s.name.clone());
                    if !values.contains(&v) {
                        values.push(v);
                    }
                }
                (yours, None, values)
            }
            Control::Board(_) => (yours.clone(), None, vec![yours]),
            Control::Toggle => {
                let on = yours == Value::Bool(true);
                (yours, None, vec![Value::Bool(on), Value::Bool(!on)])
            }
            Control::Choice(_) | Control::Colors(_) | Control::Presets(_) => {
                let options = row.control.options();
                let n = options.len();
                let k = (options.iter()).position(|(_, v)| yours == Value::Text((*v).into()));
                // The user's own first, where it is none of the presets.
                let own = (k.is_none() && matches!(row.control, Control::Presets(_)))
                    .then(|| yours.clone());
                let values = (own.into_iter())
                    .chain((0..n).map(|i| Value::Text(options[(k.unwrap_or(0) + i) % n].1.into())))
                    .collect();
                (yours, None, values)
            }
            Control::Font | Control::Text { .. } => {
                let examples = row.control.examples();
                // The user's, which need be none of them, then the others.
                let values = std::iter::once(yours.clone())
                    .chain((examples.iter()).map(|(_, v)| Value::Text((*v).into())))
                    .fold(Vec::new(), |mut vs, v| {
                        if !vs.contains(&v) {
                            vs.push(v);
                        }
                        vs
                    });
                (yours, None, values)
            }
            Control::Picker(kind) => {
                let n = Look::ALL.len();
                let k = (kind.look(config))
                    .and_then(|l| Look::ALL.iter().position(|&a| a == l))
                    .unwrap_or(0);
                let values = (0..n)
                    .map(|i| Value::Text(Look::ALL[(k + i) % n].value().into()))
                    .collect();
                (yours, None, values)
            }
        };
        let style = match (style, range) {
            (Style::Glide, None) => Style::Loops(1.6),
            (style, _) => style,
        };
        Self {
            style,
            values,
            yours,
            range,
        }
    }

    pub(super) fn at(&self, time: f32) -> Moment {
        let time = time.max(0.0);
        match (self.style, self.range) {
            (Style::Glide, Some((min, max))) => {
                let mine = ((self.yours.number() - min) / (max - min)).clamp(0.0, 1.0);
                let (far, near) = if mine < 0.5 { (1.0, 0.0) } else { (0.0, 1.0) };
                let mut stops = vec![mine, far, near, mine];
                stops.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
                let legs: Vec<(f32, f32, f32)> = (stops.windows(2))
                    .map(|w| (w[0], w[1], 0.3 + GLIDE_ALL * (w[1] - w[0]).abs()))
                    .collect();
                let total = REST_YOURS + legs.iter().map(|l| l.2 + REST_END).sum::<f32>();
                let t = time % total;
                let (mut share, mut left) = (mine, t - REST_YOURS);
                for (from, to, d) in legs {
                    if left < 0.0 {
                        break;
                    }
                    share = from + (to - from) * smoothstep(0.0, d, left);
                    left -= d + REST_END;
                }
                let resting = t < REST_YOURS;
                Moment {
                    value: if resting {
                        self.yours.clone()
                    } else {
                        Value::Number(min + share * (max - min))
                    },
                    yours: resting,
                    phase: time,
                }
            }
            (style, _) => {
                let period = match style {
                    Style::Loops(p) => p,
                    Style::Glide => 1.6,
                };
                let n = self.values.len().max(1);
                let t = time % (period * n as f32);
                let index = ((t / period) as usize).min(n - 1);
                let value = self
                    .values
                    .get(index)
                    .cloned()
                    .unwrap_or(Value::Bool(false));
                Moment {
                    yours: self.is_yours(&value),
                    value,
                    phase: t - index as f32 * period,
                }
            }
        }
    }

    /// While the user holds the setting's slider: only theirs, which the
    /// settings it is drawn with have already, as the drag goes.
    pub(super) fn holding(&self, time: f32) -> Moment {
        let phase = match self.style {
            Style::Loops(period) => time.max(0.0) % period,
            Style::Glide => time.max(0.0),
        };
        Moment {
            value: self.yours.clone(),
            yours: true,
            phase,
        }
    }

    fn is_yours(&self, v: &Value) -> bool {
        match (&self.yours, v, self.range) {
            (Value::Number(a), Value::Number(b), Some((min, max))) => {
                (a - b).abs() <= 1e-3 * (max - min)
            }
            (a, b, _) => a == b,
        }
    }
}

/// The most of a setting that shows, where the bar's shape stops it short
/// of its slider's end.
fn most(path: &str, c: &Config) -> Option<f32> {
    let t = c.bar.thickness;
    let room = |inverse_radius| {
        Edges {
            inverse_radius,
            ..bar_edges(c)
        }
        .fit(t, Side::Below)
    };
    match path {
        "bar.radius" => Some(t / 2.0),
        "bar.inverse_radius" => Some(room(f32::MAX).inverse_radius),
        _ => None,
    }
}
