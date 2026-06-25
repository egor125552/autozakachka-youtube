import { useState } from 'react';
import type { ViewId } from './types';
import { Layout } from './components/Layout';
import { DownloadView } from './components/DownloadView';
import { PlaylistsView } from './components/PlaylistsView';
import { LibraryView } from './components/LibraryView';
import { SettingsView } from './components/SettingsView';

function App() {
  const [activeView, setActiveView] = useState<ViewId>('download');

  return (
    <Layout activeView={activeView} onViewChange={setActiveView}>
      {activeView === 'download' && <DownloadView />}
      {activeView === 'playlists' && <PlaylistsView />}
      {activeView === 'library' && <LibraryView />}
      {activeView === 'settings' && <SettingsView />}
    </Layout>
  );
}

export default App;
