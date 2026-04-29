declare global {
  interface Window {
    api: {
      invoke<T = unknown>(cmd: string, args?: unknown): Promise<T>;
      on(event: string, handler: (payload: unknown) => void): () => void;
    };
  }
}

export {};
