// Run with Node 22.18+ (built-in TypeScript stripping).
import assert from 'node:assert/strict'
import {sourceTitle} from '../src/search/sourceTitle.ts'

const cases = [
  ['[汉化组] 夏日旅行 [中国翻訳]', '夏日旅行'],
  ['(C105) [社团A (作者B)] 夏日旅行 [汉化]', '夏日旅行','作者B'],
  ['[作者A] 夏日旅行 2 [無修正]', '夏日旅行 2','作者A'],
  ['【夏日旅行】','夏日旅行'],
  ['(COMITIA 147) [作家] 夏日旅行 (DL版).zip','夏日旅行','作家'],
  ['[汉化组]','[汉化组]'],
  ['  [DL版] [中国翻訳]  ','[DL版] [中国翻訳]'],
  ['第3话 夏日旅行 （後篇）','第3话 夏日旅行 （後篇）'],
  ['[第2卷] 中文标题 (后篇)','[第2卷] 中文标题 (后篇)'],
  ['A [B] C (Part 2)','A [B] C (Part 2)'],
  ['[作者] 空 白 标 题 (Digital).cbz','空 白 标 题','作者'],
  ['',''],
]
for(const [input,title,author=''] of cases) assert.deepEqual(sourceTitle(input),{title,author},input)
console.log('PASS', cases.length, 'source title cases')
