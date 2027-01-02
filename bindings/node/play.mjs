// Plays against the bot with the program beside this one, which works the same way in
// every language: node play.mjs PATH-OF-RULES-CLI [GAMES]
//
// It always passes or takes the first option. Put your own choice in `pick`.

import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'

const [path, games = '1'] = process.argv.slice(2)
if (!path) throw new Error('Say where the program rules-cli is')

const engine = spawn(path, ['serve'], { stdio: ['pipe', 'pipe', 'inherit'] })
const answers = createInterface({ input: engine.stdout })[Symbol.asyncIterator]()

/** Sends a request and waits for the answer. */
async function ask(request) {
  engine.stdin.write(JSON.stringify(request) + '\n')
  const answer = JSON.parse((await answers.next()).value)
  if (answer.type === 'error') throw new Error(`${answer.code}: ${answer.message}`)
  return answer
}

/** Gets what you may see and the decision, returns the number of an option. */
function pick(view, decision) {
  return decision.options.length - 1
}

for (let seed = 1; seed <= Number(games); seed++) {
  const { game } = await ask({
    type: 'start',
    seed,
    seats: [{ name: 'You', deck: 'red-green' }, { name: 'Bot', deck: 'white-black-blue', bot: 'rules' }],
  })
  let state = await ask({ type: 'look', game, seat: 0 })
  let choices = 0
  while (state.decision) {
    const option = pick(state.view, state.decision)
    state = await ask({ type: 'choose', game, seat: 0, option, revision: state.revision, seen: state.seen })
    choices++
  }
  console.log(`Game ${seed} after ${choices} choices:`, JSON.stringify(state.view.result))
  await ask({ type: 'close', game })
}
engine.stdin.end()
