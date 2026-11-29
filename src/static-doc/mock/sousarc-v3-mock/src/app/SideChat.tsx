interface SideChatProps {
  hidden: boolean
}

function SideChat({ hidden }: SideChatProps) {
  return (
    <aside id="side-chat" hidden={hidden}>
      Chat
    </aside>
  )
}

export default SideChat
