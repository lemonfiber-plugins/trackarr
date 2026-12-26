# Trackarr for lemonfiber

**Runs a private tracker of your own and serves what it holds to your indexer.** This
plugin adds [Trackarr](https://github.com/florianjs/trackarr) to your stack: a website
where your household uploads and finds torrents, and the tracker their torrent clients
announce to. lemonfiber hands the Torznab API Trackarr serves on to your indexer search,
so what is uploaded there is searched with everything else. The bundle neither ships nor
offers it: you install it from this repository.

Without it, what your household shares stays on whichever public tracker it was found on.

## What you get

- **Trackarr 1.6.2**, its website at `trackarr.<your domain>` through the stack's proxy,
  with a link on the stack's dashboard in the Automation group.
- **Trackarr's tracker** on port 6969 of this machine, where torrent clients on your home
  network announce. A fence holds it to the stack's own networks, so it reaches nothing
  outside the stack.
- **Its own database and cache**, which only Trackarr's website and tracker reach. They
  have no route off this machine.
- **Trackarr claimed for you.** lemonfiber registers Trackarr's first account, its
  administrator `lemonfiber`, the moment Trackarr first starts, so nobody else on your
  network can register first and run it.
- **Trackarr as a source for your indexer search**, with that administrator's key, which
  lemonfiber reads from Trackarr itself.

## What you set up

Trackarr waits for one thing only you can give it, and `lemonfiber doctor` names it
until it is given: **the announce URL.** Every torrent made on Trackarr tells its peers
where to announce: the address of Trackarr's tracker as peers outside this machine reach
it, ending in `/announce`. On your home network that is the address it reaches this
machine at, then port 6969, such as `http://192.168.1.20:6969/announce`. An address only
this machine answers reaches no peer, so Trackarr's website waits until you set one:

```
lemonfiber settings set trackarr:announce-url=http://192.168.1.20:6969/announce
```

When Trackarr first starts, lemonfiber registers its administrator, `lemonfiber`, with a
password and a panic password it makes for it. You copy no key: the adapter signs in as
that administrator and hands its Torznab key to your indexer search. If that claim cannot
be made, lemonfiber stops Trackarr again and says why, and the next start claims it
again, so Trackarr never waits on your network for whoever registers first.

### Signing in yourself

Sign in to Trackarr's website as `lemonfiber`. Both passwords are among the credentials
`lemonfiber credentials` lists, and it prints one when you ask it to reveal that one and
confirm, as for every other service lemonfiber claims. The panic password encrypts every
account and torrent Trackarr holds and restores them; keep it as you keep the
administrator's password.

The administrator's key reaches the stack's own network alone. It searches as the
administrator and can also upload torrents as it, which skip Trackarr's moderation.

Trackarr pauses sign-ins to a name for 15 minutes after 20 failed ones from anywhere.
The adapter keeps the mark Trackarr sets on a browser that signed in, in its own
configuration directory, readable by its own user alone, so its own sign-in is not paused;
a browser of yours that has not signed in as `lemonfiber` before can be, while somebody
keeps guessing. Where the adapter cannot keep the mark, its log says so and why, and its
sign-ins go on without it.

Trackarr also takes ten sign-ins from one address in five minutes. The adapter signs in
once and keeps the session in memory. Before each use it asks Trackarr whether the
session still stands, and signs in again once it does not or the password has changed. Where Trackarr answers a sign-in without
opening a session, because it asks for a second factor or has had too many, the adapter
sends no other for a minute.

### A Trackarr somebody else registered first

If Trackarr's first account is not the one lemonfiber registered, such as one you made
yourself on an earlier release, that Trackarr is yours to run and lemonfiber leaves it
alone: it registers no second account, signs in as nobody, and never sends a sign-in that
would count as failed against that account. Trackarr then serves your indexer search
nothing, and `lemonfiber doctor` says so.

Only a Trackarr holding no account can be claimed. Its accounts are kept in its database,
whose directory stays on this machine when the plugin is removed: `mounts/trackarr-postgres`
in your stack's directory, which `lemonfiber doctor` names by its full path. To have
lemonfiber claim Trackarr:

1. Remove the plugin: `lemonfiber plugin remove trackarr`.
2. Delete the directory the doctor named. Every account, torrent and setting Trackarr holds
   goes with it.
3. Install the plugin again, as you installed it first.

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
`owner.claim` and `indexer.source` contracts in front of Trackarr: a Rust crate built on
the core's adapter kit, into the image `ghcr.io/lemonfiber-plugins/trackarr`, published
from every commit on `main` and from each tag the release train cuts. The adapter
registers Trackarr's administrator through Trackarr's own sign-up while Trackarr holds no
account, with the password and panic password lemonfiber mints, and hands on the Torznab
API Trackarr serves with that administrator's key and each category Trackarr names.

Trackarr's sign-up and sign-in take no password: its pages send a salt and the verifier
the password amounts to under it. The adapter works both out as those pages do, with the
salt derived from the password rather than made at random, so the salt Trackarr hands out
for the name tells it whether the account was registered with that password before it
sends any sign-in.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The plugin's manifest |
| `images/` | The images of Trackarr's website and tracker, built from its source |
| `config/` | What Trackarr's database and cache start with |
| `Cargo.toml`, `src/` | The adapter, built on `lemonfiber-adapter-kit` |
| `Dockerfile` | The adapter's image |
| `recordings/` | What the pinned Trackarr answered each proof |
| `conformance/` | What the adapter answered each case of `owner.claim@1` and `indexer.source@1`, in front of the pinned Trackarr |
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
