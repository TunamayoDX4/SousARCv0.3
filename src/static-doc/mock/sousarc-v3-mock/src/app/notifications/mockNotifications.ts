export interface NotificationItem {
  id: string
  title: string
  description: string
  href: string
}

export const mockNotifications: readonly NotificationItem[] = [
  {
    id: 'implementation-review',
    title: 'v3実装資料',
    description: '実装前の検討項目と調査案をまとめて確認できます。',
    href: '/implementation-review/',
  },
  {
    id: 'gui-ownership',
    title: 'GUI・所有構造・用語',
    description: 'データの所属範囲と画面の操作条件を確認できます。',
    href: '/implementation-review/#feature-gui-ownership',
  },
  {
    id: 'document-editing',
    title: '文書・編集・保存',
    description: '仮編集と保存の流れに関する検討事項を確認できます。',
    href: '/implementation-review/#feature-document-editing',
  },
  {
    id: 'platform-api',
    title: '通信・認証・Native/Webの責務とAPI',
    description: '通信と認証、実行環境ごとの役割分担を確認できます。',
    href: '/implementation-review/#feature-platform-api',
  },
  {
    id: 'findings',
    title: '不足・矛盾・要明確化の一覧',
    description: '機能や分類、検索語で検討項目を探せます。',
    href: '/implementation-review/#findings',
  },
  {
    id: 'details',
    title: '詳細本文',
    description: '各項目の影響・根拠・追記事項を確認できます。',
    href: '/implementation-review/#details',
  },
  {
    id: 'diagrams',
    title: '責務・判断の図',
    description: '実装の役割分担と判断を進める順序を図で確認できます。',
    href: '/implementation-review/#diagrams',
  },
  {
    id: 'ai-research',
    title: 'AI調査案の一覧',
    description: '調査の問い・方法・成果物の案を確認できます。',
    href: '/implementation-review/#ai-research',
  },
]
