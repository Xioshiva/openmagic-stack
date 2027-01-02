# A new version

Only the owner of the repository decides when there is one, and only the owner publishes it: steps 5 and 6. Anybody can
prepare it. Until the last step nothing is published.

1. **Look at [CHANGELOG.md](../CHANGELOG.md).** What stands under *Not released yet* becomes the text of the version. Is
   everything in it, and does somebody understand it who wasn't there?
2. **Choose the number.** Before 1.0, the second number goes up if programs in Rust may have to change something, and the third
   if not. The number only changes here. Saved games don't open in a version with another number, so programs that keep
   some have to say so to their players.
3. **Write it into the files**, and open a pull request with the result:

   ```sh
   python3 tools/release.py prepare 0.2.0
   ```

4. **Wait for the checks** and merge. The pull request also builds all files to download and plays with them on Windows,
   macOS, Linux and in Node, without publishing them.
5. **Make the draft.** On the page of the [release workflow](https://github.com/Xioshiva/openmagic-stack/actions/workflows/release.yml),
   press *Run workflow*, leave everything as it is, and press the green *Run workflow*. It builds the files again from main and
   takes about ten minutes. Only the owner sees the draft.
6. **Publish the draft.** It is then among the [releases](https://github.com/Xioshiva/openmagic-stack/releases), with the files and
   the text from CHANGELOG.md. Press the pencil, read it, try the file for your own system, and press *Publish release*. This
   also sets the tag, such as `v0.2.0`, on the commit that the files were built from. It should never move to another one.

If something is wrong with the draft, delete it, correct it on main, and begin again with step 5. After it is published,
correct it with a new version.

## What is in the files

`python3 tools/release.py pack SYSTEM` makes each of them, and `try SYSTEM` unpacks it and plays games with everything in it. Both
work on your own computer, after `cargo build --release -p rules-cli -p rules-ffi`.

| SYSTEM | What |
|---|---|
| `windows-x64`, `macos-arm64`, `macos-x64`, `linux-x64`, `linux-arm64` | `rules-cli`, the C library, and the files for other languages |
| `browser` | The JavaScript package for browsers and for Node, with all cards |

The programs aren't signed. Certificates for that cost money every year, and without them Windows and macOS warn about
programs from the internet. The README in each file says what to do.

The engine isn't on crates.io, npm, PyPI or NuGet. Rust takes it from GitHub, and for the other languages the files above
are enough.
