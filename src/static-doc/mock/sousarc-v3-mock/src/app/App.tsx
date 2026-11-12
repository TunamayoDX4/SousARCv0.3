import '../style/App.css'

import PageMain from './PageMain'
import PageHeader from './PageHeader'
import PageFooter from './PageFooter'
import DocNav from './DocNav'
import SideChat from './SideChat'

interface AppProps {
  titleName: string
}

function App() {
  const props: AppProps = {
    titleName: "SousARC v0.3",
  }

  return (
    <>
      <title>{props.titleName}</title>
      <PageHeader />
      <DocNav />
      <PageMain />
      <SideChat />
      <PageFooter />
    </>
  )
}

export default App
