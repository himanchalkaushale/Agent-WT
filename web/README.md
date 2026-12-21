# agentwt web UI

React + TypeScript + Vite frontend for the local `agentwt serve` dashboard.

## Development

Start the API server in one terminal:

```console
agentwt serve --port 7878 --token dev
```

Start Vite in another:

```console
cd web
npm install
npm run dev
```

Open <http://localhost:5173/?token=dev>. Vite proxies `/api` to
`http://127.0.0.1:7878`.

## Production build

```console
cd web
npm install
npm run build
cd ..
cargo build --release
```

`web/dist` is embedded into the `agentwt` binary by `rust-embed`. If
`web/dist` is missing, `build.rs` writes a placeholder page so `cargo build`
still succeeds.

## API

The frontend talks to the same typed data the TUI uses:

- `GET /api/snapshot`
- `GET /api/config`
- `GET /api/pr`
- `POST /api/actions/{start,open,sync,stop,cleanup,forget,reconcile,gc,doctor}`

Every API request must include the `X-Agentwt-Token` header. The token is
printed in the URL when `agentwt serve` starts and is stored in
`sessionStorage` by the frontend.
