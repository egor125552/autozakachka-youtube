import { useCallback, useRef } from 'react';
import type { ViewId } from '../types';
import { SkipLink } from './accessibility/SkipLink';

interface LayoutProps {
  activeView: ViewId;
  onViewChange: (view: ViewId) => void;
  children: React.ReactNode;
}

const TABS: { id: ViewId; label: string; icon: string; ariaLabel: string }[] = [
  { id: 'download', label: 'Загрузки', icon: '⬇', ariaLabel: 'Загрузка видео' },
  { id: 'playlists', label: 'Плейлисты', icon: '☰', ariaLabel: 'Плейлисты' },
  { id: 'library', label: 'Библиотека', icon: '◈', ariaLabel: 'Библиотека файлов' },
  { id: 'settings', label: 'Настройки', icon: '⚙', ariaLabel: 'Настройки приложения' },
];

export function Layout({ activeView, onViewChange, children }: LayoutProps) {
  const tabListRef = useRef<HTMLDivElement>(null);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      const currentIndex = TABS.findIndex((t) => t.id === activeView);
      let nextIndex = currentIndex;

      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
        e.preventDefault();
        nextIndex = (currentIndex + 1) % TABS.length;
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
        e.preventDefault();
        nextIndex = (currentIndex - 1 + TABS.length) % TABS.length;
      } else if (e.key === 'Home') {
        e.preventDefault();
        nextIndex = 0;
      } else if (e.key === 'End') {
        e.preventDefault();
        nextIndex = TABS.length - 1;
      } else {
        return;
      }

      onViewChange(TABS[nextIndex].id);

      // Focus the new tab button
      const tabList = tabListRef.current;
      if (tabList) {
        const buttons = tabList.querySelectorAll<HTMLButtonElement>('[role="tab"]');
        buttons[nextIndex]?.focus();
      }
    },
    [activeView, onViewChange],
  );

  return (
    <div
      className="lg-dark"
      style={{
        display: 'flex',
        width: '100vw',
        height: '100vh',
        overflow: 'hidden',
      }}
    >
      <SkipLink targetId="main-content" />

      {/* Sidebar */}
      <aside
        className="lg-card"
        style={{
          width: 220,
          minWidth: 220,
          height: '100%',
          display: 'flex',
          flexDirection: 'column',
          borderRadius: 0,
          borderRight: '1px solid var(--lg-border-dark)',
          borderTop: 'none',
          borderBottom: 'none',
          borderLeft: 'none',
          padding: 'var(--lg-space-6) var(--lg-space-4)',
          gap: 'var(--lg-space-2)',
          flexShrink: 0,
        }}
      >
        {/* App Title */}
        <div
          className="lg-pb-4"
          style={{
            borderBottom: '1px solid rgba(255,255,255,0.08)',
            marginBottom: 'var(--lg-space-2)',
          }}
        >
          <h1
            className="lg-text-xl lg-font-bold"
            style={{
              color: 'var(--lg-accent)',
              letterSpacing: '-0.02em',
            }}
          >
            AutoZakachka
          </h1>
          <p
            className="lg-text-xs lg-font-normal"
            style={{
              color: 'var(--lg-text-muted)',
              marginTop: 'var(--lg-space-1)',
            }}
          >
            YouTube Downloader
          </p>
        </div>

        {/* Tab Navigation */}
        <nav aria-label="Основная навигация">
          <div
            ref={tabListRef}
            role="tablist"
            aria-orientation="vertical"
            onKeyDown={handleKeyDown}
            className="lg-flex-col lg-gap-1"
          >
            {TABS.map((tab) => {
              const isActive = tab.id === activeView;
              return (
                <button
                  key={tab.id}
                  role="tab"
                  id={`tab-${tab.id}`}
                  aria-selected={isActive}
                  aria-controls={`panel-${tab.id}`}
                  tabIndex={isActive ? 0 : -1}
                  onClick={() => onViewChange(tab.id)}
                  className="lg-btn"
                  style={{
                    width: '100%',
                    justifyContent: 'flex-start',
                    gap: 'var(--lg-space-3)',
                    padding: 'var(--lg-space-3) var(--lg-space-4)',
                    fontSize: 'var(--lg-text-sm)',
                    fontWeight: isActive
                      ? 'var(--lg-font-semibold)' as unknown as number
                      : 'var(--lg-font-medium)' as unknown as number,
                    color: isActive ? 'var(--lg-accent)' : 'var(--lg-text-secondary)',
                    background: isActive
                      ? 'rgba(100, 180, 255, 0.12)'
                      : 'transparent',
                    border: isActive
                      ? '1px solid rgba(100, 180, 255, 0.20)'
                      : '1px solid transparent',
                    backdropFilter: isActive ? 'blur(8px)' : 'none',
                    WebkitBackdropFilter: isActive ? 'blur(8px)' : 'none',
                    textAlign: 'left' as const,
                  }}
                >
                  <span
                    aria-hidden="true"
                    style={{ fontSize: 'var(--lg-text-lg)', width: 24, textAlign: 'center' }}
                  >
                    {tab.icon}
                  </span>
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </div>
        </nav>

        {/* Sidebar Footer */}
        <div style={{ marginTop: 'auto' }}>
          <div
            style={{
              borderTop: '1px solid rgba(255,255,255,0.08)',
              paddingTop: 'var(--lg-space-4)',
            }}
          >
            <p className="lg-text-xs lg-font-normal" style={{ color: 'var(--lg-text-muted)' }}>
              v0.1.0
            </p>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main
        id="main-content"
        role="tabpanel"
        tabIndex={0}
        aria-labelledby={`tab-${activeView}`}
        className="lg-view-enter"
        style={{
          flex: 1,
          height: '100%',
          overflow: 'auto',
          padding: 'var(--lg-space-8)',
        }}
      >
        {children}
      </main>
    </div>
  );
}
