// 构建时只注入获准的公开地址。测试和未注入的环境不提供链接。
export const toolEntries = Object.freeze(typeof __YUANHUB_TOOL_ENTRIES__ === 'undefined' ? {} : __YUANHUB_TOOL_ENTRIES__)
