use crate::weights::Weights;

const HIDDEN: usize = 640;
const GATES: usize = 4 * HIDDEN;
const LAYERS: usize = 2;
const DURATIONS: [usize; 5] = [0, 1, 2, 3, 4];
const MOST_SYMBOLS: usize = 10;

struct Matrix {
    values: Vec<f32>,
    columns: usize,
}

impl Matrix {
    fn load(weights: &Weights, name: &str, sides: [usize; 2]) -> Result<Self, String> {
        Ok(Matrix {
            values: weights.shaped(name, &sides)?,
            columns: sides[1],
        })
    }

    fn times(&self, x: &[f32], into: &mut [f32]) {
        for (row, out) in self.values.chunks_exact(self.columns).zip(into.iter_mut()) {
            *out += dot(row, x);
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0f32; 8];
    let (a_parts, a_rest) = a.as_chunks::<8>();
    let (b_parts, b_rest) = b.as_chunks::<8>();
    for (one, two) in a_parts.iter().zip(b_parts) {
        for lane in 0..8 {
            sums[lane] += one[lane] * two[lane];
        }
    }
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    sums.iter().sum::<f32>() + rest
}

fn sigmoid(value: f32) -> f32 {
    1.0 / (1.0 + (-value).exp())
}

struct Layer {
    entry: Matrix,
    back: Matrix,
    bias: Vec<f32>,
}

#[derive(Clone)]
struct State {
    hidden: Vec<Vec<f32>>,
    cells: Vec<Vec<f32>>,
}

pub struct Predictor {
    embedding: Matrix,
    layers: Vec<Layer>,
    asked: Matrix,
    asked_bias: Vec<f32>,
    out: Matrix,
    out_bias: Vec<f32>,
    blank: usize,
}

impl Predictor {
    pub fn load(weights: &Weights, vocabulary: usize) -> Result<Self, String> {
        let at = "decoder.prediction";
        let layers = (0..LAYERS)
            .map(|layer| {
                let name = format!("{at}.dec_rnn.lstm.{layer}");
                Ok(Layer {
                    entry: Matrix::load(weights, &format!("{name}.Wx"), [GATES, HIDDEN])?,
                    back: Matrix::load(weights, &format!("{name}.Wh"), [GATES, HIDDEN])?,
                    bias: weights.shaped(&format!("{name}.bias"), &[GATES])?,
                })
            })
            .collect::<Result<_, String>>()?;
        let classes = vocabulary + 1 + DURATIONS.len();
        Ok(Predictor {
            embedding: Matrix::load(
                weights,
                &format!("{at}.embed.weight"),
                [vocabulary + 1, HIDDEN],
            )?,
            layers,
            asked: Matrix::load(weights, "joint.pred.weight", [HIDDEN, HIDDEN])?,
            asked_bias: weights.shaped("joint.pred.bias", &[HIDDEN])?,
            out: Matrix::load(weights, "joint.joint_net.2.weight", [classes, HIDDEN])?,
            out_bias: weights.shaped("joint.joint_net.2.bias", &[classes])?,
            blank: vocabulary,
        })
    }

    fn stepped(&self, token: usize, state: &State) -> (Vec<f32>, State) {
        let mut x = vec![0.0; HIDDEN];
        if token != self.blank {
            let start = token * HIDDEN;
            x.copy_from_slice(&self.embedding.values[start..start + HIDDEN]);
        }
        let mut next = state.clone();
        for (at, layer) in self.layers.iter().enumerate() {
            let mut gates = layer.bias.clone();
            layer.entry.times(&x, &mut gates);
            layer.back.times(&state.hidden[at], &mut gates);
            for unit in 0..HIDDEN {
                let open = sigmoid(gates[unit]);
                let keep = sigmoid(gates[HIDDEN + unit]);
                let fresh = gates[2 * HIDDEN + unit].tanh();
                let shown = sigmoid(gates[3 * HIDDEN + unit]);
                let cell = keep * state.cells[at][unit] + open * fresh;
                next.cells[at][unit] = cell;
                next.hidden[at][unit] = shown * cell.tanh();
            }
            x = next.hidden[at].clone();
        }
        let mut asked = self.asked_bias.clone();
        self.asked.times(&x, &mut asked);
        (asked, next)
    }

    fn judged(&self, frame: &[f32], asked: &[f32]) -> (usize, usize) {
        let joined: Vec<f32> = frame
            .iter()
            .zip(asked)
            .map(|(a, b)| (a + b).max(0.0))
            .collect();
        let mut scores = self.out_bias.clone();
        self.out.times(&joined, &mut scores);
        let best = |range: &[f32]| {
            let mut found = 0;
            for (at, score) in range.iter().enumerate() {
                if *score > range[found] {
                    found = at;
                }
            }
            found
        };
        let token = best(&scores[..=self.blank]);
        let duration = DURATIONS[best(&scores[self.blank + 1..])];
        (token, duration)
    }

    pub fn tokens(&self, frames: &[f32]) -> Vec<usize> {
        let count = frames.len() / HIDDEN;
        let mut state = State {
            hidden: vec![vec![0.0; HIDDEN]; LAYERS],
            cells: vec![vec![0.0; HIDDEN]; LAYERS],
        };
        let mut said = Vec::new();
        let (mut time, mut symbols, mut last) = (0, 0, self.blank);
        let (mut asked, mut ahead) = self.stepped(last, &state);
        while time < count {
            let frame = &frames[time * HIDDEN..(time + 1) * HIDDEN];
            let (token, mut duration) = self.judged(frame, &asked);
            if token != self.blank {
                said.push(token);
                state = ahead;
                last = token;
                (asked, ahead) = self.stepped(last, &state);
            }
            symbols += 1;
            let mut stay = duration == 0;
            if stay && symbols >= MOST_SYMBOLS {
                duration += 1;
                stay = false;
            }
            time += duration;
            if !stay {
                symbols = 0;
            }
        }
        said
    }
}
