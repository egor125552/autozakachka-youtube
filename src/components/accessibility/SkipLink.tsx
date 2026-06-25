import { useCallback, useEffect, useRef, useState } from "react";
import { useFocusRing } from "react-aria";

interface SkipLinkProps {
  /** The target element ID to skip to (e.g. "main-content") */
  targetId: string;
  /** Visible text for the skip link */
  children?: string;
  /** Additional className for the skip link */
  className?: string;
}

/**
 * SkipLink — invisible until focused via keyboard (Tab).
 * Allows keyboard and screen reader users to bypass repetitive navigation
 * and jump directly to the main content area.
 *
 * @example
 * <SkipLink targetId="main-content">Перейти к основному содержимому</SkipLink>
 */
export function SkipLink({
  targetId,
  children = "Перейти к основному содержимому",
  className,
}: SkipLinkProps) {
  const ref = useRef<HTMLAnchorElement>(null);
  const [isVisible, setIsVisible] = useState(false);
  const { isFocusVisible, focusProps } = useFocusRing();

  const handleFocus = useCallback(() => setIsVisible(true), []);
  const handleBlur = useCallback(() => setIsVisible(false), []);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.addEventListener("focus", handleFocus);
    el.addEventListener("blur", handleBlur);
    return () => {
      el.removeEventListener("focus", handleFocus);
      el.removeEventListener("blur", handleBlur);
    };
  }, [handleFocus, handleBlur]);

  const handleClick = useCallback(
    (e: React.MouseEvent) => {
      e.preventDefault();
      const target = document.getElementById(targetId);
      if (target) {
        target.setAttribute("tabindex", "-1");
        target.focus();
        // Remove tabindex after blur to keep normal tab flow
        const onTargetBlur = () => {
          target.removeAttribute("tabindex");
          target.removeEventListener("blur", onTargetBlur);
        };
        target.addEventListener("blur", onTargetBlur);
      }
    },
    [targetId],
  );

  return (
    <a
      ref={ref}
      href={`#${targetId}`}
      aria-label={children}
      onClick={handleClick}
      className={className}
      style={{
        position: "absolute",
        left: 0,
        top: 0,
        zIndex: 9999,
        padding: "0.5rem 1rem",
        background: "var(--color-primary, #2563eb)",
        color: "var(--color-on-primary, #ffffff)",
        fontWeight: 600,
        fontSize: "0.875rem",
        textDecoration: "none",
        borderRadius: "0 0 0.25rem 0",
        transform: isFocusVisible && isVisible ? "translateY(0)" : "translateY(-100%)",
        opacity: isFocusVisible && isVisible ? 1 : 0,
        transition: "transform 0.15s ease, opacity 0.15s ease",
        pointerEvents: isFocusVisible && isVisible ? "auto" : "none",
        outline: isFocusVisible
          ? "2px solid var(--color-focus-ring, #4f8cff)"
          : "none",
        outlineOffset: "2px",
        ...focusProps,
      }}
    >
      {children}
    </a>
  );
}
