---
status: accepted
date: 2026-12-24
deciders: project maintainers
---

# Runtime on Akash

## Status

accepted. Supersedes `0001-runtime-environment.md`, `0006-nixos-deployment.md`, and `0007-northflank-sandbox-feasibility.md`. Replaces the Docker Compose part of `0004-containerization.md`; the bot still ships as a Docker image.

## Context

`0001-runtime-environment.md` chose an OCI Free Tier ARM VM, but `0007-northflank-sandbox-feasibility.md` records that no capacity was available in Tokyo. With `0008-data-layer-on-icp.md` the bot is stateless, so it only needs a place to run one container.

## Problem

The bot needs an always-on host that does not depend on a free tier or on one person's cloud account.

## Existing Design Assessment

The existing `Dockerfile` is enough to run the bot on any container host. Only the deployment definition is new.

## Alternatives

### Alternative A: OCI Free Tier

Free, but the VM could not be created.

### Alternative B: Northflank Sandbox or another managed platform

Little setup. Depends on an account and on the free tier continuing.

### Alternative C: Akash Network

Runs a container from a prepaid balance, with no cloud account. Providers can stop at any time.

## Decision

Use **Akash Network** (Alternative C). GitHub Actions publishes a `linux/amd64` image to GHCR, and `deploy/akash/bot.yaml` is the deployment template.

## Consequences

Positive:

- Changing providers means deploying the same file again.

Negative:

- **The provider can read the environment variables**, including the Discord token, the X client secret, and the bot's ICP key. Give each the least privilege and rotate it if a leak is suspected.
- Uptime is not guaranteed, and the deployment closes when the balance runs out. Both need monitoring.
- Updating the image is a manual step in the Akash Console.

## Required Axes Impact

- **Encapsulation:** Application code does not know where it runs.
- **Separation of concerns:** GitHub Actions builds images. Akash runs them.
- **Invariants:** Only one instance may use a Discord token at a time.
- **Consistency:** `deploy/akash/bot.yaml` is the single source of the runtime definition.
- **Fitness for purpose:** One small stateless container needs no orchestration.

## Required Design Updates

- `README.md` and `deploy/akash/README.md` describe the deployment.
- The Shuttle workflow is removed.
- The OCI, NixOS, and Northflank guides under `docs/` are marked deprecated.
