import { useQuery } from "@tanstack/react-query";
import type { ApiError } from "./gen/ApiError";
import type { Me } from "./gen/Me";
import type { Snapshot } from "./gen/Snapshot";
import type { VaultStatus } from "./gen/VaultStatus";

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {};
  if (method !== "GET") headers["x-muster"] = "1";
  if (body !== undefined) headers["content-type"] = "application/json";
  const res = await fetch(path, {
    method,
    headers,
    credentials: "same-origin",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    try {
      msg = ((await res.json()) as ApiError).error || msg;
    } catch {
      /* not JSON */
    }
    throw new Error(msg);
  }
  const text = await res.text();
  return (text ? JSON.parse(text) : {}) as T;
}

export const api = {
  get: <T>(path: string) => call<T>("GET", path),
  post: <T>(path: string, body?: unknown) => call<T>("POST", path, body),
  put: <T>(path: string, body?: unknown) => call<T>("PUT", path, body),
};

export const userName = (me: Me | undefined): string => me?.user ?? "";

export const useMe = () => useQuery({ queryKey: ["me"], queryFn: () => api.get<Me>("/api/me") });

export const useSnapshot = () =>
  useQuery({ queryKey: ["snapshot"], queryFn: () => api.get<Snapshot>("/api/snapshot") });

/** The broker's lendable Claude login: status only, never the token. */
export const useVault = () => useQuery({ queryKey: ["vault"], queryFn: () => api.get<VaultStatus>("/api/vault") });
