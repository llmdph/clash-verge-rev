import { useSyncExternalStore } from 'react'

import delayManager from '@/services/delay'

export const useGroupTesting = (groupName: string) =>
  useSyncExternalStore(
    (listener) => delayManager.subscribeTesting(listener),
    () => delayManager.isGroupTesting(groupName),
    () => false,
  )
