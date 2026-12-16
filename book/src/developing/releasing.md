# Releasing

Every version that reaches `main` is released, and nothing else is. Releasing needs no tag pushed by hand: merging a pull request that raises the version is all it takes.

## Raising the version

The version is set once for the whole workspace, in `Cargo.toml`:

```sh
just bump patch    # 0.0.3 → 0.0.4; also minor, major, or a version such as 1.0.0-rc.1
```

`just bump` also updates `Cargo.lock`. Raising the version by hand leaves the lock behind, and CI fails with "cannot update the lock file … because --locked was passed".

Every pull request into `main` has to raise the version. The exception is a branch named `fix/*`: it merges without a release, and its changes go out with the next version that is raised.

`just version-check` runs the same check as CI, against `origin/main`.

## What a merge does

Each push to `main` runs the release workflow:

1. **Version:** if `v` plus the version from `Cargo.toml` is already a tag, there's nothing to do.
2. **Test and Build:** side by side, the unit tests and the doctests, and the release build for x86-64-v2 with the package, which holds the binary and what [Installing](../using/installing.md#from-a-release) lists beside it, with a SHA-256 file.
3. **Publish:** once both have passed, a GitHub release with that tag, generated notes, the package and its checksum.

## The book

Every push to `main` also publishes this book, with the API documentation, at <https://tonigineer.github.io/tonish/>, and with it the report of the [coverage](testing.md#in-ci) of `main`'s tests. This happens whether or not the version changed, so a fix to the book from a `fix/*` branch goes online right away. The workflow is `.github/workflows/book.yml`, and you can also start it by hand from the Actions tab.

A deployment replaces the whole site, and the coverage takes longer to measure than the book to build, so the site goes online twice for each push:

1. **Build and Publish the book:** the book goes online as soon as it is built, with the last report a run on `main` kept, the `coverage-site` artifact. Without one, as on the first push or 90 days after the last, it goes online without a report.
2. **Coverage:** the [Coverage job](testing.md#in-ci), as on a pull request.
3. **Site and Publish the report:** once the coverage is measured, the book goes online again, with this push's report, after the first deployment, so that this one is the one that stays. The report is kept as the `coverage-site` artifact for 90 days, the longest GitHub keeps a public repository's artifacts, for the next push's first deployment. When the coverage fails, the first deployment stays, with the report before it.

The workflow's runs take turns, so that no deployment is cut off halfway and an older run's never comes after a newer one's: a push's book can wait for the coverage of the push before it.
