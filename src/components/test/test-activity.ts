let active = 0
const listeners = new Set<() => void>()

const emit = () => {
  listeners.forEach((listener) => listener())
}

export const beginWebsiteTest = () => {
  active += 1
  emit()
  let finished = false
  return () => {
    if (finished) return
    finished = true
    active = Math.max(0, active - 1)
    emit()
  }
}

export const subscribeWebsiteTests = (listener: () => void) => {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export const isWebsiteTesting = () => active > 0
