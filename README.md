# Trackarr for lemonfiber

**Runs a private tracker of your own and serves what it holds to your indexer.** This
plugin adds [Trackarr](https://github.com/florianjs/trackarr) to your stack: a website
where your household uploads and finds torrents, and the tracker their torrent clients
announce to. The bundle neither ships nor offers it: you install it from this
repository.

Without it, what your household shares stays on whichever public tracker it was found on.

## What you get

- **Trackarr 1.6.2**, its website at `trackarr.<your domain>` through the stack's proxy,
  with a link on the stack's dashboard in the Automation group.
- **Trackarr's tracker** on port 6969 of this machine, where torrent clients on your home
  network announce. A fence holds it to the stack's own networks, so it reaches nothing
  outside the stack.
- **Its own database and cache**, which only Trackarr's website and tracker reach. They
  have no route off this machine.

## What you set up

**The announce URL.** Every torrent made on Trackarr tells its peers where to announce:
the address of Trackarr's tracker as peers outside this machine reach it, ending in
`/announce`. On your home network that is the address it reaches this machine at, then
port 6969, such as `http://192.168.1.20:6969/announce`. An address only this machine
answers reaches no peer, so Trackarr's website waits until you set one, and
`lemonfiber doctor` says so:

```
lemonfiber settings set trackarr:announce-url=http://192.168.1.20:6969/announce
```

Then open Trackarr's website and sign up. The first account Trackarr makes is its
administrator, so sign up before anybody else on your network does.

## Where it reaches

Trackarr reaches nothing outside this machine, with one exception you turn on yourself:

- **Screenshot hosting on pixhost.to**, off until you set `trackarr:screenshots` to `on`.
  With it on, the screenshots Trackarr's upload assistant takes are sent to pixhost.to,
  an image host run by a third party, automatically and with no confirmation for each
  image. With it off, that step of the assistant fails and the torrent is published
  without screenshots.

Trackarr's own check for new releases is turned off.

## How lemonfiber carries it

This repository holds Trackarr's manifest, the images of its website and tracker built
from Trackarr's source (`images/`), and the adapter that speaks lemonfiber's
`indexer.source` contract in front of Trackarr: a Rust crate built on the core's adapter
kit, into the image `ghcr.io/lemonfiber-plugins/trackarr`, published from every commit
on `main` and from each tag the release train cuts. The adapter hands on the Torznab API
Trackarr serves, with the API key an account copied from Integrations in Trackarr's
settings and each category Trackarr names. `plugin.toml` does not run it.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The plugin's manifest |
| `images/` | The images of Trackarr's website and tracker, built from its source |
| `config/` | What Trackarr's database and cache start with |
| `Cargo.toml`, `src/` | The adapter, built on `lemonfiber-adapter-kit` |
| `Dockerfile` | The adapter's image |
| `recordings/` | What the pinned Trackarr answered each proof |
| `targets.toml` | The lemonfiber its checks run against, and the core the adapter is built on |
| `proofs.json` | What those checks said, committed |
| `status.toml` | The requirements this repository holds |

## Checks

The plugin verdict is one job of spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every proof
against its recording, and every pinned digest. `rust.yml` holds the adapter to its
format, lints, tests, every line covered and its dependency policy. This repository
holds no Python of its own. `just ci` runs the gates that need nothing but this tree.

## Licence

The adapter and the data in this repository are under the licence in `LICENSE`.
Trackarr itself is under the MIT License; its images are built from its source and
published by this repository.
