function DocNav() {
  return (
    <>
      <nav id="doc-nav">
        <div id="doc-nav-tabs" className="tab-selector">
          <input type="radio" id="work-shop" name="doc-nav-tab" defaultChecked/>
          <label htmlFor="work-shop">WorkShop</label>
          <input type="radio" id="tab2" name="doc-nav-tab" />
          <label htmlFor="tab2">Tab 2</label>
        </div>
        <div id="doc-nav-body">
          <header></header>
          <section id="doc-nav-content">
            <div className="collapse-item">
              <input type="checkbox" className="collapse-button" id="doc-nav-collapse-button" />
              <label htmlFor="doc-nav-collapse-button">
                表示条件
              </label>
              <section className="collapse-content" id="doc-nav-disp-cond">
                <input type="text" id="doc-nav-disp-cond-input"  />
                <div id="doc-nav-disp-cond-mode">
                  <input type="radio" id="doc-nav-disp-cond-mode-exact" name="doc-nav-disp-cond-mode" />
                  <label htmlFor="doc-nav-disp-cond-mode-exact">完全</label>
                  <input type="radio" id="doc-nav-disp-cond-mode-contains" name="doc-nav-disp-cond-mode" defaultChecked />
                  <label htmlFor="doc-nav-disp-cond-mode-contains">部分</label>
                  <input type="radio" id="doc-nav-disp-cond-mode-regex" name="doc-nav-disp-cond-mode" />
                  <label htmlFor="doc-nav-disp-cond-mode-regex">正規表現</label>
                </div>
                <div id="doc-nav-disp-target">
                  <input type="checkbox" id="doc-nav-disp-target-id" defaultChecked />
                  <label htmlFor="doc-nav-disp-target-id">ID</label>
                  <input type="checkbox" id="doc-nav-disp-target-title" defaultChecked />
                  <label htmlFor="doc-nav-disp-target-title">タイトル</label>
                </div>
              </section>
            </div>
            <section id="doc-nav-workshop-books">
              <table className="tree-table">
                <tbody>
                  <tr>
                    <td rowSpan={2*7} className="doc-head book"></td>
                    <td colSpan={3 - 0} className="doc-banner book">
                      <span className="doc-title book">
                        スプライト設定
                      </span>
                      <span className="doc-count book">
                        {2}/{6}({7})
                      </span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-0} className="doc-id book">sprites-ideas</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*2} className="doc-head page"></td>
                    <td colSpan={3 - 1} className="doc-banner page">
                      <span className="doc-title page">
                        スプライトの生態
                      </span>
                      <span className="doc-count page">
                        {1}/{2}
                      </span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-1} className="doc-id page">sprites-life</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*1} className="doc-head page"></td>
                    <td colSpan={3 - 2} className="doc-banner page">
                      <span className="doc-title page">
                        スプライトの子育て
                      </span>
                      <span className="doc-count page">
                        {0}/{1}
                      </span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-2} className="doc-id page">sprites-childcare</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*3} className="doc-head page"></td>
                    <td colSpan={3 - 1} className="doc-banner page">
                      <span className="doc-title page">スプライトの文化</span>
                      <span className="doc-count page">{2}/{3}</span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-1} className="doc-id page">sprites-culture</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*1} className="doc-head page"></td>
                    <td colSpan={3-2} className="doc-banner page">
                      <span className="doc-title page">スプライトの教育</span>
                      <span className="doc-count page">{0}/{1}</span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-2} className="doc-id page">sprites-education</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*1} className="doc-head page"></td>
                    <td colSpan={3-2} className="doc-banner page">
                      <span className="doc-title page">スプライトの技術</span>
                      <span className="doc-count page">{0}/{1}</span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="0.67rem" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-2} className="doc-id page">sprites-technology</td>
                  </tr>
                  <tr>
                    <td rowSpan={2*1} className="doc-head tag"></td>
                    <td colSpan={3 - 0} className="doc-banner tag">
                      <span className="doc-title tag">スプライトの設定</span>
                    </td>
                    <td rowSpan={2} className="doc-knob">
                      <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                         fill="currentColor" aria-hidden="true">
                        <circle cx="5" cy="4" r="1.5"/>
                        <circle cx="11" cy="4" r="1.5"/>
                        <circle cx="5" cy="10" r="1.5"/>
                        <circle cx="11" cy="10" r="1.5"/>
                        <circle cx="5" cy="16" r="1.5"/>
                        <circle cx="11" cy="16" r="1.5"/>
                      </svg>
                    </td>
                  </tr>
                  <tr>
                    <td colSpan={3-0} className="doc-id tag">sprites-setting</td>
                  </tr>
                </tbody>
              </table>
            </section>
            <section id="doc-nav-workshop-tags">
            </section>
          </section>
        </div>
      </nav>
    </>
  )
}

export default DocNav
