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
published by `nested-image.yml`), and the adapter that speaks the `indexer.source@1`
contract in front of Trackarr's website. The adapter is the Rust crate at the root,
built on `lemonfiber-adapter-kit` from the core at the commit `Cargo.toml` pins, into
the image the `Dockerfile` builds. `release.yml` publishes that image from every commit
on `main` and from the train's tag.

## The rules you cannot break

- **The key is the operator's.** The adapter hands on Trackarr's Torznab API with the
  `tk_` key the operator copies from Trackarr's Integrations page. lemonfiber mints none,
  registers no account and holds no sign-in; until the key is given the adapter waits,
  and Trackarr is a source for nobody.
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
