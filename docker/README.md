# Test OpenSSH server (local, throwaway)

A containerized OpenSSH server the Phase 1 spike connects to, exercising both
**password** and **public-key** auth. Local only, never for real use: it binds
to `127.0.0.1` and uses throwaway credentials.

## One-time: generate a throwaway test key

```sh
ssh-keygen -t ed25519 -N "" -f test-keys/test_ed25519
```

(The `test-keys/` folder is gitignored — keys never get committed.)

## Up / down

Start Docker Desktop first, then:

```sh
docker compose up -d     # from this docker/ folder
docker compose down
```

## Connect (sanity check)

- Host `127.0.0.1`, port `2222`, user `tester`
- Password auth: `hearth-dev-only`
- Key auth: `test-keys/test_ed25519`

```sh
ssh -p 2222 -i test-keys/test_ed25519 tester@127.0.0.1
# or password auth:
ssh -p 2222 tester@127.0.0.1
```

On first connect you'll get a host-key prompt — that's the trust-on-first-use
behavior the spike must enforce in-app.
