# Project Audit

Started: 2026-12-27

## Pass 1: Security
- [ ] `LICENSE.md`: distribution license and generated dependency attribution are incomplete; generated license content is pending.
- [ ] CI/CD: GitLab and Jenkins do not yet run the required image vulnerability scan.

## Pass 2: Code Quality
- [ ] Provider workflows: `.gitea/workflows/{beta,daily,release}.yml` still use `make` in CI and do not implement the current explicit-command, release-integrity, and permissions rules.

## Pass 3: Logic
- [ ] CI/CD: full platform build and release workflows are pending until the primary session completes code and local quality gates.

## Pass 4: Documentation
- [ ] README release and CI badges reference `.github/workflows/ci.yml`, which is not yet present.
- [ ] README, Docker docs, and container entrypoint require a final sync after the primary source and build changes land.

## Pass 5: Spec Compliance
- [ ] GitHub, Gitea, Forgejo, GitLab, and Jenkins each need the full `ci`, `release`, and Docker publishing gates required by AI.md PART 10.
- [ ] GitHub `ci.yml`, `release.yml`, and `docker.yml` are pending the required post-code validation gate.
- [ ] `docker/Dockerfile` runtime privilege-drop contract depends on the primary source implementation of `APP_UID` and `APP_GID` handling.

## Pass 6: Code Flow Trace
- [ ] Verify final workflow inputs, output artifacts, and release metadata against the completed Makefile and source implementation.
