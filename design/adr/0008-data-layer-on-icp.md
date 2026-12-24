---
status: accepted
date: 2026-12-24
deciders: project maintainers
---

# Data Layer on ICP

## Status

accepted. Supersedes `0002-database-selection.md`.

## Context

The bot stores announcements, idols, and one set of X OAuth tokens: a few hundred kilobytes, written a few dozen times a day. `0002-database-selection.md` chose PostgreSQL in Docker on an OCI VM.

## Problem

PostgreSQL ties the bot to a host with persistent storage, and someone has to run and back up that host. The runtime chosen in `0009-runtime-on-akash.md` binds persistent volumes to one provider, so data kept there is lost when the provider goes away.

## Existing Design Assessment

SQL calls were spread across the commands, the token refresh, and `src/main.rs`. No existing module owned storage, so any change of database had to touch each of them.

## Alternatives

### Alternative A: Keep PostgreSQL next to the bot

No rewrite, but the data shares the fate of one host.

### Alternative B: Managed PostgreSQL

The smallest code change. Depends on a personal account and on a free tier continuing.

### Alternative C: An ICP canister

The bot calls a canister that keeps the data in stable memory. Needs a rewrite of every SQL call, and writes take a few seconds.

## Decision

Use a single **ICP canister** (`canisters/data`) (Alternative C). The bot reaches it through `src/db.rs` with `ic-agent` and holds no state of its own.

- Join tables become `Vec<Id>` fields on the parent record.
- **Controller and admin are separate keys.** The controller replaces code. The admin, which is the bot's identity, only reads tokens and writes data. The bot's key must never be a controller, because the hosting provider can see it.

## Consequences

Positive:

- The bot can move between hosts without moving data.
- Running cost is estimated at under one US dollar a year.

Negative:

- **Announcements and idols are publicly readable** by anyone who knows the canister ID. Only the X tokens are restricted to the admin.
- Updates can exceed Discord's three-second limit, so commands must defer first.
- If the admin key is lost, a controller has to deploy a build that sets a new admin.
- Existing PostgreSQL data is not migrated automatically.

## Required Axes Impact

- **Encapsulation:** Candid calls live only in `src/db.rs`.
- **Separation of concerns:** The canister validates and stores. The bot handles Discord and X.
- **Invariants:** Only the admin can write. IDs are never reused.
- **Consistency:** `canisters/data/src/lib.rs` is the single source of the schema.
- **Fitness for purpose:** The data is small and rarely written, which suits a canister.

## Required Design Updates

- `README.md`, `.env.example`, and `canisters/data/README.md` describe the canister and its settings.
- `migrations/` and `docker-compose.yml` are removed.
