import NotificationWidget from './notifications/NotificationWidget.tsx'

function PageHeader() {
  return (
    <header>
      <section id="title">SousARC</section>
      <section id="search">
        <form onSubmit={(event) => event.preventDefault()}>
          <input type="text" id="search-input" aria-label="検索語" placeholder="Search..."
            aria-describedby="search-prototype-note" />
          <button type="submit" className="ui-button" aria-describedby="search-prototype-note"
            data-tooltip="検索はデザイン表示です">Search</button>
          <button type="button" className="ui-button" aria-describedby="search-prototype-note"
            data-tooltip="検索設定はデザイン表示です">Setting</button>
          <button type="reset" id="search-reset" className="ui-button">Reset</button>
        </form>
        <span id="search-prototype-note" hidden>検索・検索設定はデザイン表示です。Resetは検索語だけを消去します。</span>
      </section>
      <NotificationWidget />
      <section id="change-lang">
        <div className="balloon">🌐</div>
      </section>
      <section id="user-info">sousarc</section>
    </header>
  )
}

export default PageHeader
