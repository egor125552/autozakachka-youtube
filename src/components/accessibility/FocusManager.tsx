import { createContext, useMemo } from "react";
import {
  FocusScope,
  useFocusManager as useAriaFocusManager,
} from "@react-aria/focus";
import type { FocusManager as FocusManagerType } from "@react-aria/focus";

interface FocusManagerProviderProps {
  /** Whether to contain focus within this scope (e.g. for modals) */
  contain?: boolean;
  /** Whether to restore focus when scope unmounts */
  restoreFocus?: boolean;
  /** Whether to auto-focus the first focusable element on mount */
  autoFocus?: boolean;
  children: React.ReactNode;
}

const FocusManagerContext = createContext<FocusManagerType | null>(null);

/**
 * Returns the current FocusManager for programmatic focus navigation
 * within a FocusManagerProvider.
 *
 * @example
 * const fm = useFocusManager();
 * fm?.focusNext();
 * fm?.focusPrevious({ wrap: true });
 */
export function useFocusManager(): FocusManagerType | undefined {
  return useAriaFocusManager();
}

/**
 * FocusManagerProvider — wraps react-aria's FocusScope with a context
 * that exposes the FocusManager for programmatic focus navigation.
 *
 * @example
 * <FocusManagerProvider contain restoreFocus autoFocus>
 *   <button>First</button>
 *   <button>Second</button>
 * </FocusManagerProvider>
 */
export function FocusManagerProvider({
  contain = false,
  restoreFocus = false,
  autoFocus = false,
  children,
}: FocusManagerProviderProps) {
  const value = useMemo(() => (contain ? "managed" : null), [contain]);

  return (
    <FocusManagerContext.Provider value={value as unknown as FocusManagerType | null}>
      <FocusScope
        contain={contain}
        restoreFocus={restoreFocus}
        autoFocus={autoFocus}
      >
        {children}
      </FocusScope>
    </FocusManagerContext.Provider>
  );
}

// Re-export for convenience
export { FocusScope } from "@react-aria/focus";
