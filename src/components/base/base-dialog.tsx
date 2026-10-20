import {
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  type SxProps,
  type Theme,
} from '@mui/material'
import { ReactNode, useState } from 'react'

interface Props {
  title: ReactNode
  open: boolean
  okBtn?: ReactNode
  cancelBtn?: ReactNode
  disableEnforceFocus?: boolean
  disableOk?: boolean
  disableCancel?: boolean
  disableFooter?: boolean
  contentSx?: SxProps<Theme>
  children?: ReactNode
  loading?: boolean
  onOk?: () => void | Promise<void>
  onCancel?: () => void
  onClose?: () => void
}

export interface DialogRef {
  open: () => void
  close: () => void
}

export const BaseDialog: React.FC<Props> = ({
  open,
  title,
  children,
  okBtn,
  cancelBtn,
  disableEnforceFocus,
  contentSx,
  disableCancel,
  disableOk,
  disableFooter,
  loading,
  onOk,
  onCancel,
  onClose,
}) => {
  const [pending, setPending] = useState(false)
  const busy = Boolean(loading) || pending

  const handleOk = () => {
    if (!onOk || busy) return
    const result = onOk()
    if (
      result == null ||
      typeof (result as Promise<void>).then !== 'function'
    ) {
      return
    }
    setPending(true)
    void Promise.resolve(result).finally(() => setPending(false))
  }

  return (
    <Dialog
      open={open}
      onClose={busy ? () => undefined : onClose}
      disableEnforceFocus={disableEnforceFocus}
    >
      <DialogTitle>{title}</DialogTitle>

      <DialogContent sx={contentSx}>{children}</DialogContent>

      {!disableFooter && (
        <DialogActions>
          {!disableCancel && (
            <Button variant="outlined" onClick={onCancel} disabled={busy}>
              {cancelBtn}
            </Button>
          )}
          {!disableOk && (
            <Button
              loading={busy}
              disabled={disableOk}
              variant="contained"
              onClick={handleOk}
            >
              {okBtn}
            </Button>
          )}
        </DialogActions>
      )}
    </Dialog>
  )
}
