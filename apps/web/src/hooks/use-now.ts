import { useEffect, useState } from 'react';

/** The time, read again every half minute while `isTicking`. */
export function useNow(isTicking = true) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!isTicking) return;
    const timer = setInterval(() => {
      setNow(Date.now());
    }, 30_000);
    return () => {
      clearInterval(timer);
    };
  }, [isTicking]);
  return now;
}
