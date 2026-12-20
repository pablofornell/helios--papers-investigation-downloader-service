// The fields of science on arXiv. Each field has one hue, and the hues go once around the color wheel in this order,
// so that neighbors in the list are neighbors in color.

export interface Category {
  id: string;
  name: string;
}

export interface Field {
  id: string;
  name: string;
  /** For narrow places. */
  short: string;
  /** The hue in OKLCH degrees. */
  hue: number;
  /** Empty when the archive has no subjects. */
  categories: Category[];
}

const field = (id: string, hue: number, name: string, short: string, list = ''): Field => ({
  id,
  name,
  short,
  hue,
  categories: list
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const at = line.indexOf(' ');
      return { id: `${id}.${line.slice(0, at)}`, name: line.slice(at + 1) };
    }),
});

export const FIELDS: Field[] = [
  field('astro-ph', 18, 'Astrophysics', 'Astrophysics', `
    CO Cosmology and Nongalactic Astrophysics
    EP Earth and Planetary Astrophysics
    GA Astrophysics of Galaxies
    HE High Energy Astrophysical Phenomena
    IM Instrumentation and Methods
    SR Solar and Stellar Astrophysics`),
  field('gr-qc', 29, 'General Relativity and Quantum Cosmology', 'Relativity'),
  field('hep-ph', 39, 'High Energy Physics, Phenomenology', 'HEP Phenomenology'),
  field('hep-th', 48, 'High Energy Physics, Theory', 'HEP Theory'),
  field('hep-ex', 57, 'High Energy Physics, Experiment', 'HEP Experiment'),
  field('hep-lat', 66, 'High Energy Physics, Lattice', 'HEP Lattice'),
  field('nucl-ex', 75, 'Nuclear Experiment', 'Nuclear Experiment'),
  field('nucl-th', 84, 'Nuclear Theory', 'Nuclear Theory'),
  field('physics', 95, 'Physics', 'Physics', `
    acc-ph Accelerator Physics
    ao-ph Atmospheric and Oceanic Physics
    app-ph Applied Physics
    atm-clus Atomic and Molecular Clusters
    atom-ph Atomic Physics
    bio-ph Biological Physics
    chem-ph Chemical Physics
    class-ph Classical Physics
    comp-ph Computational Physics
    data-an Data Analysis, Statistics and Probability
    ed-ph Physics Education
    flu-dyn Fluid Dynamics
    gen-ph General Physics
    geo-ph Geophysics
    hist-ph History and Philosophy of Physics
    ins-det Instrumentation and Detectors
    med-ph Medical Physics
    optics Optics
    plasm-ph Plasma Physics
    pop-ph Popular Physics
    soc-ph Physics and Society
    space-ph Space Physics`),
  field('cond-mat', 112, 'Condensed Matter', 'Condensed Matter', `
    dis-nn Disordered Systems and Neural Networks
    mes-hall Mesoscale and Nanoscale Physics
    mtrl-sci Materials Science
    other Other Condensed Matter
    quant-gas Quantum Gases
    soft Soft Condensed Matter
    stat-mech Statistical Mechanics
    str-el Strongly Correlated Electrons
    supr-con Superconductivity`),
  field('nlin', 128, 'Nonlinear Sciences', 'Nonlinear Sciences', `
    AO Adaptation and Self-Organizing Systems
    CD Chaotic Dynamics
    CG Cellular Automata and Lattice Gases
    PS Pattern Formation and Solitons
    SI Exactly Solvable and Integrable Systems`),
  field('q-bio', 146, 'Quantitative Biology', 'Quantitative Biology', `
    BM Biomolecules
    CB Cell Behavior
    GN Genomics
    MN Molecular Networks
    NC Neurons and Cognition
    OT Other Quantitative Biology
    PE Populations and Evolution
    QM Quantitative Methods
    SC Subcellular Processes
    TO Tissues and Organs`),
  field('econ', 162, 'Economics', 'Economics', `
    EM Econometrics
    GN General Economics
    TH Theoretical Economics`),
  field('q-fin', 176, 'Quantitative Finance', 'Quantitative Finance', `
    CP Computational Finance
    EC Economics
    GN General Finance
    MF Mathematical Finance
    PM Portfolio Management
    PR Pricing of Securities
    RM Risk Management
    ST Statistical Finance
    TR Trading and Market Microstructure`),
  field('stat', 192, 'Statistics', 'Statistics', `
    AP Applications
    CO Computation
    ME Methodology
    ML Machine Learning
    OT Other Statistics
    TH Statistics Theory`),
  field('eess', 214, 'Electrical Engineering and Systems Science', 'Electrical Engineering', `
    AS Audio and Speech Processing
    IV Image and Video Processing
    SP Signal Processing
    SY Systems and Control`),
  field('cs', 244, 'Computer Science', 'Computer Science', `
    AI Artificial Intelligence
    AR Hardware Architecture
    CC Computational Complexity
    CE Computational Engineering, Finance, and Science
    CG Computational Geometry
    CL Computation and Language
    CR Cryptography and Security
    CV Computer Vision and Pattern Recognition
    CY Computers and Society
    DB Databases
    DC Distributed, Parallel, and Cluster Computing
    DL Digital Libraries
    DM Discrete Mathematics
    DS Data Structures and Algorithms
    ET Emerging Technologies
    FL Formal Languages and Automata Theory
    GL General Literature
    GR Graphics
    GT Computer Science and Game Theory
    HC Human-Computer Interaction
    IR Information Retrieval
    IT Information Theory
    LG Machine Learning
    LO Logic in Computer Science
    MA Multiagent Systems
    MM Multimedia
    MS Mathematical Software
    NA Numerical Analysis
    NE Neural and Evolutionary Computing
    NI Networking and Internet Architecture
    OH Other Computer Science
    OS Operating Systems
    PF Performance
    PL Programming Languages
    RO Robotics
    SC Symbolic Computation
    SD Sound
    SE Software Engineering
    SI Social and Information Networks
    SY Systems and Control`),
  field('math', 270, 'Mathematics', 'Mathematics', `
    AC Commutative Algebra
    AG Algebraic Geometry
    AP Analysis of PDEs
    AT Algebraic Topology
    CA Classical Analysis and ODEs
    CO Combinatorics
    CT Category Theory
    CV Complex Variables
    DG Differential Geometry
    DS Dynamical Systems
    FA Functional Analysis
    GM General Mathematics
    GN General Topology
    GR Group Theory
    GT Geometric Topology
    HO History and Overview
    IT Information Theory
    KT K-Theory and Homology
    LO Logic
    MG Metric Geometry
    MP Mathematical Physics
    NA Numerical Analysis
    NT Number Theory
    OA Operator Algebras
    OC Optimization and Control
    PR Probability
    QA Quantum Algebra
    RA Rings and Algebras
    RT Representation Theory
    SG Symplectic Geometry
    SP Spectral Theory
    ST Statistics Theory`),
  field('math-ph', 288, 'Mathematical Physics', 'Mathematical Physics'),
  field('quant-ph', 306, 'Quantum Physics', 'Quantum Physics'),
];

const BY_ID = new Map(FIELDS.map((one) => [one.id, one]));
const CATEGORY = new Map(FIELDS.flatMap((one) => one.categories.map((category) => [category.id, category.name] as const)));

/** Archives from the first years of arXiv. Their papers still have these names. */
const OLD: Record<string, string> = {
  'alg-geom': 'math', 'dg-ga': 'math', 'funct-an': 'math', 'q-alg': 'math',
  'adap-org': 'nlin', 'chao-dyn': 'nlin', 'comp-gas': 'nlin', 'patt-sol': 'nlin', 'solv-int': 'nlin',
  'cmp-lg': 'cs',
  'mtrl-th': 'cond-mat', 'supr-con': 'cond-mat',
  'acc-phys': 'physics', 'ao-sci': 'physics', 'atom-ph': 'physics', 'bayes-an': 'physics', 'chem-ph': 'physics', 'plasm-ph': 'physics',
};

/** The archive of a category, or null for a name that nobody knows. */
export function fieldOf(category: string | null | undefined): Field | null {
  const archive = (category ?? '').split('.')[0] ?? '';
  return BY_ID.get(archive) ?? BY_ID.get(OLD[archive] ?? '') ?? null;
}

export const fieldById = (id: string): Field | null => BY_ID.get(id) ?? null;
export const isArchive = (name: string): boolean => BY_ID.has(name) || name in OLD;

/** `cs.LG` gives "Machine Learning"; `cs` gives "Computer Science"; an unknown one gives itself. */
export const categoryName = (id: string): string => CATEGORY.get(id) ?? BY_ID.get(id)?.name ?? id;
export const isCategory = (id: string): boolean => CATEGORY.has(id) || BY_ID.has(id);
