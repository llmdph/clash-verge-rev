import { Box, CircularProgress } from '@mui/material'
import {
  createElement,
  isValidElement,
  type ReactNode,
  useRef,
  useState,
} from 'react'

import noop from '@/utils/noop'

interface Props<Value> {
  value?: Value
  valueProps?: string
  onChangeProps?: string
  waitTime?: number
  onChange?: (value: Value) => void
  onFormat?: (...args: any[]) => Value
  onGuard?: (value: Value, oldValue: Value) => Promise<void>
  onCatch?: (error: Error) => void
  children: ReactNode
}

export function GuardState<T>(props: Props<T>) {
  const {
    value,
    children,
    valueProps = 'value',
    onChangeProps = 'onChange',
    waitTime = 0, // debounce wait time default 0
    onGuard = noop,
    onCatch = noop,
    onChange = noop,
    onFormat,
  } = props

  const lockRef = useRef(false)
  const saveRef = useRef(value)
  const lastRef = useRef(0)
  const timeRef = useRef<any>(undefined)
  const [pending, setPending] = useState(false)
  const indicate = onGuard !== noop

  if (!isValidElement(children)) {
    return children as any
  }

  const runGuard = async (next: T, prev: T) => {
    if (indicate) setPending(true)
    try {
      await onGuard(next, prev)
    } finally {
      if (indicate) setPending(false)
    }
  }

  const childProps = { ...(children.props as Record<string, any>) }

  childProps[valueProps] = value
  childProps[onChangeProps] = async (...args: any[]) => {
    if (lockRef.current) return
    lockRef.current = true

    try {
      const newValue = onFormat ? onFormat(...args) : (args[0] as T)
      onChange(newValue)

      const now = Date.now()

      if (waitTime <= 0 || now - lastRef.current >= waitTime) {
        saveRef.current = value
      }

      lastRef.current = now

      if (waitTime <= 0) {
        await runGuard(newValue, value!)
        lockRef.current = false
      } else {
        clearTimeout(timeRef.current)

        timeRef.current = setTimeout(async () => {
          try {
            await runGuard(newValue, saveRef.current!)
          } catch (err: any) {
            onChange(saveRef.current!)
            onCatch(err)
          } finally {
            lockRef.current = false
          }
        }, waitTime)
      }
    } catch (err: any) {
      onChange(saveRef.current!)
      onCatch(err)
      lockRef.current = false
    }
  }
  const { children: nestedChildren, ...restProps } = childProps
  const control = createElement(children.type, restProps, nestedChildren)
  if (!pending) return control

  return (
    <Box
      component="span"
      sx={{ display: 'inline-flex', alignItems: 'center', gap: 1 }}
    >
      <CircularProgress size={16} />
      {control}
    </Box>
  )
}
