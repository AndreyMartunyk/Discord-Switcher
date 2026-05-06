import React from 'react';
import type { ConnectionStatus } from '../../shared/types';
import { useT } from '../i18n/LanguageContext';

interface Props {
  status: ConnectionStatus;
}

export function StatusBadge({ status }: Props) {
  const t = useT();

  const labels: Record<ConnectionStatus, string> = {
    disconnected: t.statusDisconnected,
    connecting: t.statusConnecting,
    connected: t.statusConnected,
    error: t.statusError,
  };

  return (
    <span className={`status-badge ${status}`}>
      <span className="dot" />
      {labels[status]}
    </span>
  );
}
