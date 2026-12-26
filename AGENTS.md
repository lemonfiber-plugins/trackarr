# AGENTS.md — lemonfiber-plugins/trackarr

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

Trackarr as a first-party lemonfiber plugin filling `indexer.source`: `plugin.toml`,
the images of Trackarr's website and tracker built from its source (`images/`,
published by `nested-image.yml`), and the adapter that speaks the `owner.claim@1` and
`indexer.source@1` contracts in front of Trackarr's website. The adapter is the Rust crate at the root,
built on `lemonfiber-adapter-kit` from the core at the commit `Cargo.toml` pins, into
the image the `Dockerfile` builds. `release.yml` publishes that image from every commit
on `main` and from the train's tag.

## The rules you cannot break

- **lemonfiber claims Trackarr and touches nobody else's account** (`D1-R29` to
  `D1-R31`). The adapter registers the administrator `lemonfiber` through Trackarr's own
  sign-up only while `/api/auth/status` says Trackarr holds no account, with the minted
  `password` and `panic` from `upstream.json`. It never registers a second account, and
  never signs in where the salt Trackarr hands out for the name is not the one it derives
  from the password: Trackarr counts each refused sign-in against the name and pauses it.
  The key it hands on is that administrator's own, read signed in as it; the plugin
  declares no operator key.
- **`accounts_in` names the database** (`ARCH-R987`). Trackarr's accounts are rows in
  `trackarr-postgres`, so a Trackarr somebody else holds is freed by removing the plugin,
  deleting that service's mount tree and installing it again. lemonfiber has no command
  that resets one service's data, so nothing here tells the operator to reset it.
- **The derivation is Trackarr's.** The verifier and the proof of work follow Trackarr's
  pages at the pinned release (`app/utils/crypto.ts`, `shared/utils/pow.ts`), proved by
  known answers; the salt's derivation is the adapter's and must never change, or every
  claimed Trackarr reads as somebody else's.
- **No secret is told or answered.** The passwords, the verifier, Trackarr's mark, its
  session and the key never reach a line the adapter tells, a refusal it answers or a
  test's failure message; `src/trackarr/secrecy.rs` counts what leaks without printing
  it. The mark is kept owner-only (`0600`) through the kit's `Shared`, and a mark that
  cannot be kept is told to the adapter's log, naming why and never the mark.
- **The test Trackarr refuses what Trackarr refuses.** `src/trackarr/testing/standing.rs`
  stands in for Trackarr's sign-up, sign-in, status and key as its source answers them;
  move it with the source when the pin moves.
- **The announce URL is the operator's setting.** Trackarr's website waits until
  `trackarr:announce-url` is set: a default only this machine answers reaches no peer.
- **Trackarr reaches nothing outside the machine** but pixhost.to, and only while the
  operator turns on `trackarr:screenshots`. Its release check is off
  (`UPDATE_CHECK=false`). A new host read from Trackarr's source is a new `opens` behind
  a setting of its own, with `read_at` moved to the tag it was read at.
- **The database and the cache are joined siblings.** Only Trackarr's website and
  tracker reach them, and neither has a route off the host.
- **The tracker is held inside the stack** (`network = { internal = true }`): its fence
  passes nothing it sends but to the stack's own networks.
- **A secret lands in a URL through `within`**, never through an image patched to read
  it apart, and the cache's password through its starting `valkey.conf`, never on a
  command line.
- **Every image is under an OSI-approved licence** (`F2-R5`). The cache is Valkey, under
  BSD-3-Clause; Redis 7.4 is under RSALv2 and SSPLv1 alone, and neither is.
  Nothing automatic reads an image's licence: whoever moves an image reads it from the
  image's own source.
- **Every service declares `reaches` and `asks_for`** (`ARCH-R270`).
- **No Python here.** The reader is spec's `first-party-plugin` workflow's.
- **No `unwrap`, `expect`, `panic` or indexing** outside tests. The lints in
  `Cargo.toml` are the core's.
- **The core's crates move with the train.** The `rev` in `Cargo.toml` is the core
  commit `targets.toml` names, the same for every `lemonfiber-*` crate.
- **Moving an image's digest** means recording every response again against the new
  image, and moving Trackarr's tag means reading its outbound hosts again.
