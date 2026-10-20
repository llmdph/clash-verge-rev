export type PendingProxySelection = {
  groupName: string
  proxyName: string
}

let pending: PendingProxySelection | null = null
const listeners = new Set<() => void>()

export const getPendingProxySelection = () => pending

export const subscribePendingProxySelection = (listener: () => void) => {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export const setPendingProxySelection = (next: PendingProxySelection | null) => {
  if (
    pending?.groupName === next?.groupName &&
    pending?.proxyName === next?.proxyName
  ) {
    return
  }
  pending = next
  listeners.forEach((listener) => listener())
}
