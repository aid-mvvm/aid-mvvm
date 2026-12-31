declare module "next/navigation" {
  export interface ReadonlyURLSearchParams {
    get(name: string): string | null;
    getAll(name: string): string[];
    has(name: string): boolean;
    keys(): IterableIterator<string>;
    values(): IterableIterator<string>;
    entries(): IterableIterator<[string, string]>;
    forEach(callback: (value: string, key: string) => void): void;
    toString(): string;
    readonly size: number;
  }

  export interface AppRouterInstance {
    push(href: string, options?: { scroll?: boolean }): void;
    replace(href: string, options?: { scroll?: boolean }): void;
    back(): void;
    forward(): void;
    refresh(): void;
    prefetch(href: string, options?: { kind?: "auto" | "full" }): void;
  }

  export function usePathname(): string | null;
  export function useSearchParams(): ReadonlyURLSearchParams | null;
  export function useRouter(): AppRouterInstance;
}
