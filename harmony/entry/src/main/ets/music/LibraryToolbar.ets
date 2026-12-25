import { Header, Action, Segmented } from '../common/Controls'

@Component
export struct LibraryToolbar {
  @StorageProp('uiFont') uiFont: string = ''
  @Prop count: number = 0
  @Prop compact: boolean = false
  @Prop busy: boolean = false
  @Prop tab: number = 0
  @Prop query: string = ''
  statistics: () => void = () => {}
  add: (copy: boolean) => void = () => {}
  search: (value: string) => void = () => {}
  change: (index: number) => void = () => {}

  build() {
    Column({ space: this.compact ? 4 : 9 }) {
      if (!this.compact) {
        Row({ space: 6 }) {
          Header({ title: '音乐库 · ' + this.count + ' 首', back: false, action: '统计',
            tap: this.statistics }).layoutWeight(1)
          Action({ text: '设置', tap: () => this.getUIContext().getRouter().pushUrl({ url: 'pages/Settings' }) })
        }.width('100%')
      }
      Row({ space: 8 }) {
        Search({ value: this.query, placeholder: this.tab === 4 ? '搜索歌单' : '搜索歌曲、专辑或歌手' })
          .textFont({ family: this.uiFont }).placeholderFont({ family: this.uiFont }).layoutWeight(1).height(42)
          .onChange(this.search)
        Button(this.busy ? '导入中…' : '导入').fontFamily(this.uiFont).fontColor($r('app.color.on_primary'))
          .backgroundColor($r('app.color.primary')).fontSize(14).enabled(!this.busy)
          .bindMenu([{ value: '引用原文件', action: () => this.add(false) },
            { value: '保存离线副本', action: () => this.add(true) }])
        if (this.compact) {
          Button('···').width(44).height(42).fontSize(19).fontColor($r('app.color.primary'))
            .backgroundColor($r('app.color.surface')).accessibilityText('更多操作').bindMenu([
            { value: '收听统计', action: this.statistics },
            { value: '设置', action: () => this.getUIContext().getRouter().pushUrl({ url: 'pages/Settings' }) }
          ])
        }
      }.width('100%')
      Scroll() {
        Column() {
          Segmented({ names: ['歌曲', '专辑', '歌手', '收藏', '歌单', '最近'], selected: this.tab, change: this.change })
        }.width('100%').constraintSize({ minWidth: 304 })
      }.width('100%').height(54).scrollable(ScrollDirection.Horizontal).scrollBar(BarState.Off)
    }.width('100%')
  }
}
