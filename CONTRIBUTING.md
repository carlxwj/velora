# Contributing to Velora

Bug reports, ideas and pull requests are welcome. Please follow the [code of conduct](CODE_OF_CONDUCT.md),
and send security problems through the private form in [SECURITY.md](SECURITY.md).

If the problem also exists in [RustCord](https://github.com/VRonGitHub/RustCord), which Velora is based on,
consider fixing it there first, so both projects get it.

## Getting set up

[Build from source](README.md#build-from-source) lists the tools. Then:

```sh
cargo run -- --demo        # simulated servers and messages, no account needed
cargo test --workspace
cargo clippy --workspace
```

Use demo mode for interface work. Don't test with loops or scripts on a real account.

## What a change needs

- No polling, and nothing done every frame that could be done once. If a change could cost memory or CPU,
  measure before and after (Settings → Process Viewer).
- No telemetry. The token goes to discord.com only, and never into logs or error messages. A change that
  contacts a new host says why, and adds it to the README.
- No automation, self-bot features or bulk actions, and no plugin that deceives others or gives access to
  something the account doesn't have.
- None of Discord's logo, icons, artwork, fonts or code.
- New screens respect zoom, text size, High Contrast and Reduced Motion.
- One topic per pull request, a test for logic that can be tested, and screenshots for interface changes.
- A new dependency needs a reason, and a licence that allows its use here.

## Licence

Velora is under the [PolyForm Noncommercial License 1.0.0](LICENSE), and the voice crate under MIT OR
Apache-2.0. By opening a pull request you agree that your contribution is released under the licence of the
code it changes.
