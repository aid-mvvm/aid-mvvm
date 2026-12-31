"use client";

import { useMemo } from "react";
import {
  usePathname,
  useRouter,
  useSearchParams,
  type AppRouterInstance,
} from "next/navigation";

export interface AppRouterAdapter {
  readonly href: string;
  push(href: string): void;
  replace(href: string): void;
  back(): void;
  subscribe?(callback: () => void): () => void;
}

export function useNextAppRouterAdapter(): AppRouterAdapter {
  const pathname = usePathname();
  const searchParams = useSearchParams();
  const router: AppRouterInstance = useRouter();
  const search = searchParams ? searchParams.toString() : "";
  const href = search ? `${pathname ?? "/"}?${search}` : pathname ?? "/";

  return useMemo<AppRouterAdapter>(() => {
    return {
      href,
      push(nextHref: string) {
        router.push(nextHref);
      },
      replace(nextHref: string) {
        router.replace(nextHref);
      },
      back() {
        router.back();
      },
    };
  }, [href, router]);
}
