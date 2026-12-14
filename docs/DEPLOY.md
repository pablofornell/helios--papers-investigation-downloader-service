# PIDS deploy guide

A short guide to install PIDS on a server. The [README](../README.md) has all the details.

## Before you start

- The server runs Linux with systemd.
- The NFS share is mounted with the `hard` option.
- The paper folder already exists on the share. The installer does not create it.
- You know which user ID owns that folder on the NFS server.

## 1. Build

Run this in the project folder. The order matters: the server contains the web page.

```sh
cd web && pnpm install && pnpm build && cd ..
cargo build --release -p pids-server
```

You need a current stable Rust, Node.js and pnpm.

## 2. Install

Use your own folder. Choose one of these:

```sh
# Run as a new "pids" user
sudo bash deploy/install.sh "$PWD/target/release/pids-server" /mnt/share/papers

# Same, but with the ID that owns the folder on the NFS server
sudo bash deploy/install.sh --uid 2000 --gid 2000 "$PWD/target/release/pids-server" /mnt/share/papers

# Run as a user that already exists
sudo bash deploy/install.sh --user NAME "$PWD/target/release/pids-server" /mnt/share/papers
```

If the ID already belongs to a user on the server (1000 often does), use `--user`.

Check that the service user can write (use your `--user` name instead of `pids` if you chose one):

```sh
sudo -u pids sh -c 'touch /mnt/share/papers/.w && rm /mnt/share/papers/.w' && echo OK
```

## 3. Open it

1. Read the password: `sudo grep '^PIDS_PASSWORD=' /etc/pids/pids.env`
2. On the server, open http://127.0.0.1:8760
3. Go to **Settings**, type the paper folder, and select **Test**.
4. Check that it says the folder is on the network. If not, the share is not mounted: stop here.
5. Select **Initialize** and confirm. Then select **Use this folder**.

To use PIDS from other computers, set `PIDS_BIND=0.0.0.0:8760` in `/etc/pids/pids.env`, then run `sudo systemctl restart pids`.

## Things to know

- **`.pids-root`**: this file marks the right folder. Without it, PIDS writes no papers. This stops it from filling the local disk when the share is not mounted. If it goes missing, check the mount first. Do not initialize again until the share is back.
- **Folders that do not work**: anything in `/home`, `/root`, `/tmp`, `/var/tmp`, `/run/user`, `/usr`, `/etc` or `/boot`.
- **Allowed folders**: to use another folder later, add it to `PIDS_ALLOWED_ROOTS` (separate with `:`) and restart.
- **Database**: it is in `/var/lib/pids` (`pids.db`). Keep it on the local disk, never on NFS. Only the service user (and root) can read the folder.
- **Saved SerpApi key**: it is in `/var/lib/pids/serpapi_key`, readable by the service user only. Remove it in the settings of the web interface. A saved key wins over `PIDS_SERPAPI_KEY`.
- **Checks**: PIDS checks the size that the source announced, and the start and end marks of the PDF. It does not check a checksum, because no source gives one. The `sha256` of a done job is the hash that PIDS computed. It is a record, not a check against the source.
- **Pause**: a paused queue stays paused after a restart.
- **Storage lost**: jobs wait with the reason `storage_unavailable`, and go on when the folder and its marker are back.
- **Password**: use only letters and digits.
- **Security**: PIDS uses plain HTTP. Use it on a network you trust, or put an HTTPS proxy in front (see the README).

## Everyday commands

```sh
systemctl status pids            # Is it running?
journalctl -u pids -n 50         # Last messages
sudo systemctl restart pids      # Restart after a settings change
curl http://127.0.0.1:8760/api/health
```

**Update:** get the new code, build again, and run the same install command. Your settings and your papers stay. A download in progress is stopped by the restart: check its job afterwards.

## If something fails

| Problem | Try this |
|---|---|
| The service does not start | Read `journalctl -u pids -n 50`. An empty password stops it. |
| "Not writable" | Give the service user write access on the NFS server. |
| "path_not_allowed" | Add the folder to `PIDS_ALLOWED_ROOTS` and restart. |
| Jobs wait for storage | Check the mount with `findmnt`, then look for `.pids-root`. |
| Other computers cannot connect | Check `PIDS_BIND` and the firewall (port 8760). |
| "forbidden_origin" behind a proxy | The proxy must keep the `Host` header, including the port. |
| "scholar_key_missing" | Save a SerpApi key, or use import instead. |
| "source_unavailable" | arXiv or SerpApi did not answer. Try again later. |

## Not tested yet

The installer and the service have not run on a real server. Check both after the first install.
