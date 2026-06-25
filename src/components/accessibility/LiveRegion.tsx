import { useCallback, useEffect, useRef } from "react";
import { announce, clearAnnouncer } from "@react-aria/live-announcer";

type AssertivePriority = "assertive" | "polite";

interface LiveRegionProps {
  /** The message to announce. When it changes, a new announcement fires. */
  message: string;
  /** Announcement priority. "assertive" interrupts, "polite" waits. */
  priority?: AssertivePriority;
  /** Whether the live region is active (can be toggled). Defaults to true. */
  enabled?: boolean;
  /** Visual-only: set to true to hide the live region visually. Always screen-reader accessible. */
  "aria-hidden"?: boolean;
  /** Additional className for the live region element */
  className?: string;
  /** Render the live region as a child instead of default <div> */
  children?: React.ReactNode;
}

/**
 * LiveRegion — announces dynamic content changes to screen readers
 * via ARIA live regions powered by @react-aria/live-announcer.
 *
 * Can be used declaratively (pass `message` prop) or imperatively
 * via the `useLiveRegion` hook.
 *
 * @example
 * // Declarative
 * <LiveRegion message="Загрузка завершена" priority="polite" />
 *
 * @example
 * // Imperative
 * const { announceMessage, clear } = useLiveRegion();
 * announceMessage("Видео скачано", "assertive");
 */
export function LiveRegion({
  message,
  priority = "polite",
  enabled = true,
  className,
}: LiveRegionProps) {
  const lastMessage = useRef("");

  useEffect(() => {
    if (!enabled || !message || message === lastMessage.current) return;
    lastMessage.current = message;
    announce(message, priority);
  }, [message, priority, enabled]);

  useEffect(() => {
    return () => {
      clearAnnouncer(priority);
    };
  }, [priority]);

  return (
    <div
      role="status"
      aria-live={priority}
      aria-atomic="true"
      className={className}
      style={{
        position: "absolute",
        width: "1px",
        height: "1px",
        padding: 0,
        margin: "-1px",
        overflow: "hidden",
        clip: "rect(0, 0, 0, 0)",
        whiteSpace: "nowrap",
        borderWidth: 0,
      }}
    >
      {message}
    </div>
  );
}

interface UseLiveRegionReturn {
  /** Announce a message to screen readers */
  announceMessage: (message: string, priority?: AssertivePriority) => void;
  /** Clear any currently announced messages */
  clear: (assertiveness?: AssertivePriority) => void;
}

/**
 * useLiveRegion — imperative hook for announcing messages to screen readers.
 *
 * @example
 * const { announceMessage, clear } = useLiveRegion();
 * // Announce on some event
 * announceMessage("Видео успешно скачано!", "polite");
 * // Clear
 * clear();
 */
export function useLiveRegion(): UseLiveRegionReturn {
  const announceMessage = useCallback(
    (message: string, priority: AssertivePriority = "polite") => {
      announce(message, priority);
    },
    [],
  );

  const clear = useCallback((assertiveness: "assertive" | "polite" = "polite") => {
    clearAnnouncer(assertiveness);
  }, []);

  return { announceMessage, clear };
}
