import Account from './auth/Account'
import Reader from './reader/Reader'
import './theme.css'

export default function App() {
  return (
    <Account>
      {(user, controls) => <Reader key={user.key} owner={user.key} displayName={user.display_name} accountControls={controls} />}
    </Account>
  )
}
