import { Container, getContainer } from "@cloudflare/containers";

export interface Env {
  WPRS: DurableObjectNamespace<WprsContainer>;
  DATABASE_URL: string;
  R2_BUCKET?: string;
  R2_ENDPOINT?: string;
  R2_ACCESS_KEY_ID?: string;
  R2_SECRET_ACCESS_KEY?: string;
  R2_PUBLIC_URL?: string;
  BLOB_READ_WRITE_TOKEN?: string;
  WPRS_STORAGE_DRIVER?: string;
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
    this.envVars = {
      PORT: "8080",
      DATABASE_URL: env.DATABASE_URL ?? "",
      WPRS_STORAGE_DRIVER:
        env.WPRS_STORAGE_DRIVER ??
        (env.BLOB_READ_WRITE_TOKEN ? "vercel_blob" : env.R2_BUCKET ? "s3" : "local"),
      R2_BUCKET: env.R2_BUCKET ?? "",
      R2_ENDPOINT: env.R2_ENDPOINT ?? "",
      R2_ACCESS_KEY_ID: env.R2_ACCESS_KEY_ID ?? "",
      R2_SECRET_ACCESS_KEY: env.R2_SECRET_ACCESS_KEY ?? "",
      R2_PUBLIC_URL: env.R2_PUBLIC_URL ?? "",
      BLOB_READ_WRITE_TOKEN: env.BLOB_READ_WRITE_TOKEN ?? "",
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
    const container = getContainer(env.WPRS, "primary");
    return container.fetch(request);
  },
};
