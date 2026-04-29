import { useEffect } from 'react';

export function useAppEvent<T>(event: string, handler: (payload: T) => void) {
  useEffect(() => {
    const unlisten = window.api.on(event, (payload) => handler(payload as T));
    return unlisten;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [event]);
}
