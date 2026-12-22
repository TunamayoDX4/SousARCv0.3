import Account from './auth/Account'
import Reader from './reader/Reader'
import './theme.css'

export default function App() {
  return (
    <Account>
      {(user, controls, batchExportEnabled) => (
        <Reader key={user.key} owner={user.key} accountControls={controls} batchExportEnabled={batchExportEnabled} />
      )}
    </Account>
  )
}
