import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";

/** Value from the ReducedMotionContext */
interface ReducedMotionContextValue {
  /** Whether the user prefers reduced motion */
  prefersReducedMotion: boolean;
}

const ReducedMotionContext = createContext<ReducedMotionContextValue>({
  prefersReducedMotion: false,
});

const MOTION_MEDIA_QUERY = "(prefers-reduced-motion: reduce)";

/**
 * useReducedMotion — detects the user's `prefers-reduced-motion` preference.
 *
 * @example
 * const { prefersReducedMotion } = useReducedMotion();
 * <div style={{ animation: prefersReducedMotion ? "none" : "slideIn 0.3s" }}>
 */
export function useReducedMotion(): ReducedMotionContextValue {
  return useContext(ReducedMotionContext);
}

interface ReducedMotionProviderProps {
  children: React.ReactNode;
  /** Override: force reduced motion regardless of system preference */
  forceReducedMotion?: boolean;
}

/**
 * ReducedMotionProvider — wraps the app (or subtree) to detect and provide
 * the user's `prefers-reduced-motion` media query preference via context.
 *
 * @example
 * <ReducedMotionProvider>
 *   <App />
 * </ReducedMotionProvider>
 */
export function ReducedMotionProvider({
  children,
  forceReducedMotion,
}: ReducedMotionProviderProps) {
  const [prefersReducedMotion, setPrefersReducedMotion] = useState(() => {
    if (forceReducedMotion !== undefined) return forceReducedMotion;
    if (typeof window === "undefined") return false;
    return window.matchMedia(MOTION_MEDIA_QUERY).matches;
  });

  useEffect(() => {
    if (forceReducedMotion !== undefined) {
      setPrefersReducedMotion(forceReducedMotion);
      return;
    }

    const mql = window.matchMedia(MOTION_MEDIA_QUERY);
    const handler = (e: MediaQueryListEvent) => setPrefersReducedMotion(e.matches);

    setPrefersReducedMotion(mql.matches);
    mql.addEventListener("change", handler);
    return () => mql.removeEventListener("change", handler);
  }, [forceReducedMotion]);

  const value = useMemo(
    () => ({ prefersReducedMotion }),
    [prefersReducedMotion],
  );

  return (
    <ReducedMotionContext.Provider value={value}>
      {children}
    </ReducedMotionContext.Provider>
  );
}

interface ReducedMotionProps {
  /** Content rendered when motion IS allowed */
  children: React.ReactNode;
  /** Content rendered when user prefers reduced motion */
  reduced?: React.ReactNode;
  /** CSS class applied to wrapper when reduced motion is active */
  reducedClassName?: string;
  /** Inline styles applied to wrapper when reduced motion is active */
  reducedStyle?: React.CSSProperties;
}

/**
 * ReducedMotion — conditional renderer based on motion preference.
 * Shows `children` normally, or `reduced` fallback when the user prefers
 * reduced motion.
 *
 * @example
 * <ReducedMotion
 *   reduced={<span>Загрузка...</span>}
 * >
 *   <animated-spinner />
 * </ReducedMotion>
 */
export function ReducedMotion({
  children,
  reduced,
  reducedClassName,
  reducedStyle,
}: ReducedMotionProps) {
  const { prefersReducedMotion } = useReducedMotion();

  if (prefersReducedMotion && reduced !== undefined) {
    return reducedClassName || reducedStyle ? (
      <div className={reducedClassName} style={reducedStyle}>
        {reduced}
      </div>
    ) : (
      <>{reduced}</>
    );
  }

  return <>{children}</>;
}
