function PageHeader() {
  const notifyCount = 4;
  const notifyCountDisplay = notifyCount > 99 ? "99+" : notifyCount;

  return (
    <>
      <header>
        <section id="title">SousARC</section>
        <section id="search"><form>
          <input type="text" id="search-input" placeholder="Search..." />
          <button type="submit">Search</button>
          <button type="reset" id="search-reset">Reset</button>
        </form></section>
        <section id="info-balloon">
          <div className="balloon">ℹ️</div>
          <div className="notify-count">{notifyCountDisplay}</div>
        </section>
        <section id="change-lang">
          <div className="balloon">🌐</div>
        </section>
        <section id="user-info">sousarc</section>
      </header>
    </>
  )
}

export default PageHeader
