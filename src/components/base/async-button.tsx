import Button, { type ButtonProps } from '@mui/material/Button'
import { useState } from 'react'

type AsyncClick = (
  event: React.MouseEvent<HTMLButtonElement>,
) => void | Promise<unknown>

const isThenable = (value: unknown): value is Promise<unknown> =>
  typeof value === 'object' &&
  value !== null &&
  typeof (value as Promise<unknown>).then === 'function'

export const AsyncButton = ({
  onClick,
  loading,
  disabled,
  ...props
}: Omit<ButtonProps, 'onClick'> & { onClick?: AsyncClick }) => {
  const [pending, setPending] = useState(false)
  const busy = Boolean(loading) || pending

  return (
    <Button
      {...props}
      disabled={disabled || busy}
      loading={busy}
      onClick={(event) => {
        if (!onClick || busy) return
        const result = onClick(event)
        if (!isThenable(result)) return
        setPending(true)
        void Promise.resolve(result).finally(() => setPending(false))
      }}
    />
  )
}
