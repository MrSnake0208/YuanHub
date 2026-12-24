const leads = {
  刘辩: { flowers: ['红蓼'], titles: ['不会认错', '有何露骨', '心之所向', '暂借血色相拥', '只影向谁去'] },
  傅融: { flowers: ['朱栾'], titles: ['唯一要事', '大狗狗爱好者', '以身犯险', '最险恶的地方', '腹心', '恻隐'] },
  袁基: { flowers: ['郁竹', '青竹'], titles: ['胸有成竹', '似曾相识', '曾患难', '共天下'] },
  左慈: { flowers: ['香雪', '白梅'], titles: ['好久不见', '蒿里吟'] },
  孙策: { flowers: ['荼蘼', '荼靡'], titles: ['我不害怕', '立场问题'] }
}
const sharedSeries = /^(花笺传情|千里传音|鸢衔秘记|爱花之人|生动的他|恋念缠绵|心纸居|忆往昔|红鸾照夜)·[零一二三四五六七八九十百千]+$/
export const leadOptions = ['男主', ...Object.keys(leads)]

export function matchesPerson(entry, person, categories) {
  if (person === '密探') return !!entry.operator_ids?.length
  if (!leadOptions.includes(person)) return entry.operator_ids?.includes(person)

  const category = categories.find(item => item.category_id === entry.category_id)?.name
  if (category === '恋念缠绵') {
    return person === '男主' || [person, ...leads[person].flowers].some(word =>
      entry.name.includes(word) || entry.condition.includes(word))
  }
  if (category !== '绣衣天下') return false
  if (person === '男主') return sharedSeries.test(entry.name) || Object.values(leads).some(lead => lead.titles.includes(entry.name))
  return leads[person].titles.includes(entry.name)
}
