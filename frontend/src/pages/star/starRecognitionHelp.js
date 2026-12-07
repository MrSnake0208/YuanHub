export const recognitionExamples = {
  screenshots: [
    { title: '主星截图示例', src: '/tutorial/star/recognition-main-example.webp' },
    { title: '辅星截图示例', src: '/tutorial/star/recognition-support-example.webp' },
    { title: '经验星曜截图示例', src: '/tutorial/star/recognition-exp-example.webp' },
  ],
  overlap: [{ title: '重叠示例', src: '/tutorial/star/recognition-overlap-example.webp', caption: '紫色框部分是两张截图中重复出现的同一整行。选择前一张和后一张后，添加关系即可。' }],
}

export const bagReviewInfo = {
  intro: '每张截图都会保留对应的识别结果。\n一般只需要处理看起来有问题的内容，不用把所有结果重新确认一遍。',
  sections: [
    { title: '查看整页', body: '查看完整原始截图，确认这条结果在截图里的位置和上下文。' },
    { title: '查看全部候选', body: '展开当前图片识别出的全部候选，方便检查漏识或误识。' },
    { title: '保留', body: '将当前候选保留为有效结果。\n正常识别并已经保留的结果，一般不需要再点这个按钮。\n如果有星石被误归到「忽略」，可以用「保留」恢复。' },
    { title: '忽略', body: '这条内容不需要进入背包时，可以忽略。' },
    { title: '修改', body: '名称、等级、品质等识别有误时，可以手动修改。\n确认修改后会立即写回当前背包。' },
  ],
}
