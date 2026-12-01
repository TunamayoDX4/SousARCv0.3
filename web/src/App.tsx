import Account from './auth/Account'
import Reader from './reader/Reader'

export default function App() {
  return (
    <Account>
      {(user, controls) => <Reader key={user.key} displayName={user.display_name} accountControls={controls} />}
    </Account>
  )
}
