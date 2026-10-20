import { useSyncExternalStore } from 'react'

import {
  getPendingProxySelection,
  subscribePendingProxySelection,
} from '@/services/proxy-selection-pending'

export const usePendingProxySelection = () =>
  useSyncExternalStore(
    subscribePendingProxySelection,
    getPendingProxySelection,
    () => null,
  )
