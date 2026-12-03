import { Container, getContainer } from "@cloudflare/containers";

export interface Env {
  WPRS: DurableObjectNamespace<WprsContainer>;
  // Leave DATABASE_URL unset to run 100% on Cloudflare (embedded SQLite + Litestream -> R2).
  // Set DATABASE_URL to use external PostgreSQL (e.g. Neon, Supabase).
  DATABASE_URL?: string;
  CLOUDFLARE_ACCOUNT_ID?: string;
  R2_BUCKET?: string;
  R2_ENDPOINT?: string;
  R2_REGION?: string;
  R2_ACCESS_KEY_ID?: string;
  R2_SECRET_ACCESS_KEY?: string;
  R2_PUBLIC_URL?: string;
  BLOB_READ_WRITE_TOKEN?: string;
  WPRS_STORAGE_DRIVER?: string;
  WPRS_LITESTREAM?: string;
  WPRS_LITESTREAM_PATH?: string;
  WPRS_SECRET_SEED?: string;
  WPRS_SITE_URL?: string;
  WPRS_SITE_TITLE?: string;
  WPRS_ADMIN_USER?: string;
  WPRS_ADMIN_EMAIL?: string;
  WPRS_ADMIN_PASSWORD?: string;
  WPRS_CACHE_SHARED?: string;
  WPRS_PAGE_CACHE?: string;
}

export class WprsContainer extends Container<Env> {
  defaultPort = 8080;
  sleepAfter = "15m";

  constructor(ctx: ConstructorParameters<typeof Container<Env>>[0], env: Env) {
    super(ctx, env);
    const r2Endpoint =
      env.R2_ENDPOINT ||
      (env.CLOUDFLARE_ACCOUNT_ID
        ? `https://${env.CLOUDFLARE_ACCOUNT_ID}.r2.cloudflarestorage.com`
        : "");

    this.envVars = {
      PORT: "8080",
      DATABASE_URL: env.DATABASE_URL ?? "",
      WPRS_STORAGE_DRIVER:
        env.WPRS_STORAGE_DRIVER ??
        (env.BLOB_READ_WRITE_TOKEN ? "vercel_blob" : env.R2_BUCKET ? "s3" : "local"),
      R2_BUCKET: env.R2_BUCKET ?? "",
      R2_ENDPOINT: r2Endpoint,
      R2_REGION: env.R2_REGION ?? "auto",
      R2_ACCESS_KEY_ID: env.R2_ACCESS_KEY_ID ?? "",
      R2_SECRET_ACCESS_KEY: env.R2_SECRET_ACCESS_KEY ?? "",
      R2_PUBLIC_URL: env.R2_PUBLIC_URL ?? "",
      BLOB_READ_WRITE_TOKEN: env.BLOB_READ_WRITE_TOKEN ?? "",
      WPRS_LITESTREAM: env.WPRS_LITESTREAM ?? "auto",
      WPRS_LITESTREAM_PATH: env.WPRS_LITESTREAM_PATH ?? "db/site.sqlite",
      WPRS_SECRET_SEED: env.WPRS_SECRET_SEED ?? "",
      WPRS_SITE_URL: env.WPRS_SITE_URL ?? "",
      WPRS_SITE_TITLE: env.WPRS_SITE_TITLE ?? "",
      WPRS_ADMIN_USER: env.WPRS_ADMIN_USER ?? "",
      WPRS_ADMIN_EMAIL: env.WPRS_ADMIN_EMAIL ?? "",
      WPRS_ADMIN_PASSWORD: env.WPRS_ADMIN_PASSWORD ?? "",
      WPRS_CACHE_SHARED: env.WPRS_CACHE_SHARED ?? "true",
      WPRS_PAGE_CACHE: env.WPRS_PAGE_CACHE ?? "true",
    };
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    const headers = new Headers(request.headers);
    headers.set("X-Forwarded-Proto", url.protocol.replace(":", ""));
    headers.set("X-Forwarded-Host", url.host);
    // Let Cloudflare's edge handle Brotli/Gzip compression so the Worker can
    // inspect/upgrade any http:// origin links in text responses cleanly.
    headers.set("Accept-Encoding", "identity");
    const forwarded = new Request(request, { headers });
    const container = getContainer(env.WPRS, "primary");
    const response = await container.fetch(forwarded);

    if (url.protocol !== "https:") {
      return response;
    }

    const httpOrigin = `http://${url.host}`;
    const httpsOrigin = `https://${url.host}`;
    const resHeaders = new Headers(response.headers);
    let headersChanged = false;

    const loc = resHeaders.get("location");
    if (loc && loc.startsWith(httpOrigin)) {
      resHeaders.set("location", `${httpsOrigin}${loc.slice(httpOrigin.length)}`);
      headersChanged = true;
    }

    const ct = (resHeaders.get("content-type") ?? "").toLowerCase();
    const isTextPayload =
      ct.startsWith("text/html") ||
      ct.startsWith("text/css") ||
      ct.startsWith("application/javascript") ||
      ct.startsWith("application/json") ||
      ct.startsWith("application/xml") ||
      ct.startsWith("application/rss+xml");

    if (isTextPayload && !resHeaders.has("content-encoding")) {
      const bodyText = await response.text();
      if (bodyText.includes(httpOrigin)) {
        const upgraded = bodyText.replaceAll(httpOrigin, httpsOrigin);
        resHeaders.delete("content-length");
        return new Response(upgraded, {
          status: response.status,
          statusText: response.statusText,
          headers: resHeaders,
        });
      }
      return new Response(bodyText, {
        status: response.status,
        statusText: response.statusText,
        headers: resHeaders,
      });
    }

    if (headersChanged) {
      return new Response(response.body, {
        status: response.status,
        statusText: response.statusText,
        headers: resHeaders,
      });
    }
    return response;
  },
};
