# PIDS, Papers Investigation Downloader Service

PIDS finds scientific papers and downloads them to a paper folder on your network. You use it from a web browser or from the desktop app. It is part of the Helios family.

PIDS downloads one paper at a time, oldest job first. It checks each PDF. It writes three files for each paper.

New here? Read the short [deploy guide](docs/DEPLOY.md).

## Sources

- **arXiv.** PIDS searches arXiv with its official API. The PDFs come from arXiv. PIDS waits 15 seconds between two arXiv PDFs, as a courtesy.
- **Google Scholar.** PIDS never scrapes Scholar. Its `robots.txt` forbids automated access. Instead, you can:
  1. **Import** results. Search Scholar in your browser, then paste BibTeX, or arXiv or PDF links, into PIDS. PIDS only reads the text. It makes no network request.
  2. **Search in PIDS** with an optional [SerpApi](https://serpapi.com) key. SerpApi is a paid service with a free plan. The search text is sent to SerpApi.

A paper can also come from a direct PDF link. PIDS refuses links to private network addresses.

## Requirements

- Linux with systemd, for the service install.
- A current stable Rust, to build the server and the desktop app.
- Node.js and pnpm, for the web interface.
- A paper folder on an NFS share or on a local disk.

## Build

The server contains the web interface. Build the web part first.

```sh
cd web && pnpm install && pnpm build
cd ..
cargo build --release -p pids-server
```

The server is `target/release/pids-server`.

## Quick try

This runs PIDS on your machine with a temporary paper folder. It is not a service.

```sh
TRY_DIR="$(mktemp -d)"
mkdir -p "$TRY_DIR/papers"
PIDS_PASSWORD=try-only-password \
PIDS_DATA_DIR="$TRY_DIR/data" \
PIDS_ALLOWED_ROOTS="$TRY_DIR" \
./target/release/pids-server
```

In a second terminal, log in, create the `.pids-root` marker, and set the paper folder:

```sh
B=http://127.0.0.1:8760
curl -c "$TRY_DIR/cookies" -H 'Content-Type: application/json' -d '{"password":"try-only-password"}' "$B/api/login"
curl -b "$TRY_DIR/cookies" -H 'Content-Type: application/json' -d "{\"path\":\"$TRY_DIR/papers\"}" "$B/api/storage/initialize"
curl -b "$TRY_DIR/cookies" -H 'Content-Type: application/json' -X PUT -d "{\"paper_path\":\"$TRY_DIR/papers\"}" "$B/api/settings"
```

Then open http://127.0.0.1:8760 in your browser. Stop the server with Ctrl+C.

## Install as a service

1. Mount the paper share with a hard mount (see [NFS notes](#nfs-notes)).
2. Create the paper folder on the share. The installer does not create it. It cannot be at or below `/home`, `/root`, `/tmp`, `/var/tmp`, `/run/user`, `/usr`, `/etc` or `/boot`, because the service cannot use those folders.
3. Build the server.
4. From the repository root, run the installer with the binary and the paper folder:

```sh
sudo bash deploy/install.sh "$PWD/target/release/pids-server" /mnt/papers-share/papers
```

The installer creates the `pids` user and group, copies the binary to `/usr/local/bin/pids-server`, and creates `/etc/pids/pids.env` with a random password. It installs and starts the service, then checks `/api/health`. It checks all arguments first, so a wrong call changes nothing.

Read the generated password with:

```sh
sudo grep '^PIDS_PASSWORD=' /etc/pids/pids.env
```

An existing `/etc/pids/pids.env` is never changed. The installer only makes it readable by root alone. It never creates the paper folder or the `.pids-root` marker.

Options:

- `--uid N` and `--gid N` give the `pids` user and group a fixed id. Use the id that owns the folder on the NFS server.
- `--user NAME` runs the service as an existing account. `root` is refused. The account needs write access to the paper folder. Later runs keep this choice. To go back to the `pids` user, delete `/etc/systemd/system/pids.service.d/10-user.conf` and run the installer again.

Paths must be absolute, with only letters, digits, `.`, `_`, `/` and `-`.

### Reach PIDS from other computers

By default PIDS listens on `127.0.0.1:8760`, this machine only. To allow other computers, set `PIDS_BIND=0.0.0.0:8760` in `/etc/pids/pids.env`, then run `sudo systemctl restart pids`. This is plain HTTP, so use it on a trusted network only.

## Configuration

PIDS reads `/etc/pids/pids.env` when the service starts. Restart the service after a change. The file `deploy/pids.env.example` explains each setting. Write values without quotes.

| Variable | Default | Meaning |
|---|---|---|
| `PIDS_PASSWORD` | none, required | Password of the web interface. An empty value stops the server. |
| `PIDS_BIND` | `127.0.0.1:8760` | Address and port to listen on. The default is this machine only. |
| `PIDS_DATA_DIR` | `./data` | Folder for the database `pids.db`, the saved key `serpapi_key` (both mode 0600) and temporary downloads. The service sets `/var/lib/pids`. |
| `PIDS_ALLOWED_ROOTS` | `/mnt` | Colon-separated folders that can contain the paper folder. Absolute paths. |
| `PIDS_SERPAPI_KEY` | not set | SerpApi key, for searching Scholar in PIDS. A key saved in the web interface wins over it. |
| `PIDS_ARXIV_DELAY_SECS` | `15` | Pause between two arXiv PDFs. 15 is the arXiv `Crawl-delay`. 3 is the smallest value. |
| `PIDS_ARXIV_API_BASE`, `PIDS_ARXIV_BASE`, `PIDS_SERPAPI_BASE` | `https://export.arxiv.org`, `https://arxiv.org`, `https://serpapi.com` | Other addresses, for tests. When `PIDS_ARXIV_BASE` is not the default, PDFs of arXiv papers come from it, and `PIDS_ARXIV_DELAY_SECS` can be 0. |
| `RUST_LOG` | `info` | Log level. |

The paper folder is set in the web interface, not in this file. It must be inside one of the `PIDS_ALLOWED_ROOTS` folders.

## NFS notes

- **Ownership.** PIDS never runs as root, so `root_squash` does not matter. With NFS, the server checks the user id of each request. Give `pids` the id that owns the folder on the share, with `--uid` and `--gid`, or use `--user`.
- **Hard mounts.** Use `hard` mounts. A file call then waits for the server instead of failing in the middle of a write. Do not use `soft` mounts for the paper folder.
- **The `.pids-root` marker.** PIDS writes nothing into a folder without a file named `.pids-root`. This protects your disk: when the share is not mounted, the path is an empty folder on the local disk. Create the marker from the storage settings in the web interface, or with `POST /api/storage/initialize` (see `docs/api.md`). The folder must exist first.

An example `/etc/fstab` line. Replace the export with your own:

```text
nas.lan:/export/papers  /mnt/papers-share  nfs  rw,hard,nofail,_netdev,x-systemd.automount,x-systemd.idle-timeout=600  0  0
```

The service starts even when the share is missing. It waits, and goes on when the share and its marker are back. The unit keeps system folders read-only and hides home folders and `/tmp`, so the paper folder cannot be there.

## How downloads behave

- **Folders.** A paper goes to `<paper folder>/<year>/`, or to `undated/` when it has no year. Each paper gives three files: `<name>.pdf`, `<name>.bib` and `<name>.json`. The name starts with the first author's last name, then the year and the title. It ends with the arXiv id and version. It has no characters that a file system refuses, and it is at most 180 bytes. A job keeps its folder when you change the settings.
- **Queue.** One job runs at a time, oldest first. Between two arXiv PDFs, PIDS waits. You can pause the queue. A pause lets the running job finish and starts no other. It survives a restart.
- **Download.** PIDS downloads each PDF to its data folder, checks it, and then copies it to the paper folder.
- **Checks.** PIDS checks the size that the source announced, and the start and end marks of the PDF. A done job shows `verified: size`, or `verified: format` when no size was announced. PIDS does not check a checksum, because no source gives one. The arXiv ETag is not the file's SHA-256, so PIDS never compares it. PIDS stores the SHA-256 that it computed, in the `sha256` field. That is a record, not a check.
- **Errors.** A failed job shows its cause, such as a file that is not a PDF, a full disk, or a source that does not answer.
- **Waiting.** A job shows why it waits: `storage_unavailable`, `source_rate_limited` or `network_retry`.
- **Cancel and retry.** You can cancel a queued or running job. You can retry a failed or cancelled job, unless another job has the same paper. A retry uses the paper folder of the settings.
- **Delete.** You can delete a done, failed or cancelled job. Its files stay in the paper folder.

## Use

- **Search arXiv** by words, title, author, abstract or category, with a year range and a sort order. Results come 25 at a time.
- **Search Scholar** with a SerpApi key. Results come 10 at a time.
- **Import** up to 200 BibTeX entries, arXiv ids, or arXiv or PDF links at a time. An entry without an arXiv id or PDF link has no file yet. PIDS can look up its arXiv paper.
- **Queue** up to 100 papers at a time.
- **Export** the BibTeX of the done papers.
- **Read** the PDF of a done job in the app.

## Desktop app

The desktop app is in `apps/desktop`. Build the program with:

```sh
cargo build --release -p pids-desktop --features tauri/custom-protocol
```

This builds the program only. The release workflow makes the installers.

## HTTPS

PIDS speaks plain HTTP. For use outside a trusted LAN, put HTTPS in front of it with a reverse proxy, and keep PIDS on `127.0.0.1:8760`. A Caddy example:

```text
pids.example.com {
    reverse_proxy 127.0.0.1:8760 {
        flush_interval -1
    }
}
```

- Do not change the Host header in the proxy. PIDS refuses requests whose Origin and Host headers differ.
- `flush_interval -1` sends live job updates at once. PIDS sends them on `/api/events`.

This example is not tested here. Check it with `caddy validate` before you use it.

## Security notes

- Use a long password of letters and digits. The installer makes a 32-character one.
- `/etc/pids/pids.env` is readable by root only. It holds the password and `PIDS_SERPAPI_KEY`.
- A saved SerpApi key is in `serpapi_key` in the data folder (mode 0600). No route returns the key.
- Five wrong passwords per minute from one address give `429`.
- The session cookie is HttpOnly and SameSite=Strict. Non-GET requests need a JSON content type, and a foreign Origin is refused.
- Titles, authors and abstracts come from strangers. The app shows them as text, never as HTML.
- The service runs as `pids`, with systemd hardening: no new privileges, no extra capabilities, a read-only system, hidden home folders and a private `/tmp`.
- Do not put PIDS on the internet without HTTPS and a firewall.

## Papers and copyright

- arXiv papers are for personal or research use.
- The copyright stays with the authors.
- Do not serve the papers to the public.

## Development

```sh
cargo test -p pids-server

cd web && pnpm check && pnpm test
cd web && pnpm dev
```

If the Playwright tests report missing browsers, run `pnpm exec playwright install`.

`pnpm test` uses a mock server. To test the real server with the real arXiv in a browser, build the interface, then the server, and run `cd web && node e2e/live.mjs ../target/release/pids-server`. It needs the internet and downloads one paper.

## CI and releases

- `.github/workflows/ci.yml` runs on every push to `main` and every pull request. It checks and builds the web interface and runs its end-to-end tests. Then it runs rustfmt, clippy and the tests of the server and the desktop app.
- `.github/workflows/release.yml` runs when you push a tag `vX.Y.Z`. The tag must equal the version in `Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` and `web/package.json`. It publishes the server `pids-server-linux-x86_64`, the desktop installers for Linux and Windows, and `SHA256SUMS`. A manual run builds everything and publishes nothing.

To release, change the version in those three files and in the `pids-server` and `pids-desktop` entries of `Cargo.lock`. Use [Semantic Versioning](https://semver.org/). Commit, then:

```sh
git tag -a v0.1.0 -m "PIDS 0.1.0"
git push origin main v0.1.0
```

## License

MIT. See [LICENSE](LICENSE).
