// Package ir: the valoric interlingua — a closed typed algebra for application
// construction. An App is data: cells (state), edges (projections), and a root
// node (structure). Every projection (canvas, text, running app) is derived
// from this one artifact. The enums are closed: the compiler enumerates every
// switch, so an invalid program is unrepresentable, not handled.

mod canonical;
mod gates;
mod parse;

pub use gates::*;
pub use parse::*;

use std::fmt;

// ---- Identity types ----

/// NodeId: [a-z][a-z0-9-]{0,63}, unique per tree.
pub type NodeId = String;

/// CellId: separate namespace, unique per app.
pub type CellId = String;

// ---- Direction / columns / spacing ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Dir {
    H,
    V,
}

impl fmt::Display for Dir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Dir::H => write!(f, "h"),
            Dir::V => write!(f, "v"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Cols {
    C2,
    C3,
    C4,
    C6,
}

impl fmt::Display for Cols {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cols::C2 => write!(f, "2"),
            Cols::C3 => write!(f, "3"),
            Cols::C4 => write!(f, "4"),
            Cols::C6 => write!(f, "6"),
        }
    }
}

impl Cols {
    pub fn count(&self) -> usize {
        match self {
            Cols::C2 => 2,
            Cols::C3 => 3,
            Cols::C4 => 4,
            Cols::C6 => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpaceRank {
    Micro,
    Inline,
    Within,
    GroupPad,
    Between,
    Sections,
    Page,
}

impl fmt::Display for SpaceRank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpaceRank::Micro => write!(f, "micro"),
            SpaceRank::Inline => write!(f, "inline"),
            SpaceRank::Within => write!(f, "within-group"),
            SpaceRank::GroupPad => write!(f, "group-pad"),
            SpaceRank::Between => write!(f, "between-groups"),
            SpaceRank::Sections => write!(f, "between-sections"),
            SpaceRank::Page => write!(f, "page"),
        }
    }
}

// ---- Types ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ty {
    Int,
    Str,
    Bool,
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Int => write!(f, "int"),
            Ty::Str => write!(f, "str"),
            Ty::Bool => write!(f, "bool"),
        }
    }
}

// ---- Values ----

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Val {
    Int(i64),
    Str(String),
    Bool(bool),
    List(VList),
    Rec(VRec),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VList {
    pub of: Ty,
    pub items: Vec<Val>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VRec {
    pub fields: Vec<(String, Val)>,
}

impl Val {
    pub fn ty_of(&self) -> Ty {
        match self {
            Val::Int(_) => Ty::Int,
            Val::Str(_) => Ty::Str,
            Val::Bool(_) => Ty::Bool,
            Val::List(l) => l.of,
            Val::Rec(_) => Ty::Str,
        }
    }

    pub fn zero(t: Ty) -> Val {
        match t {
            Ty::Int => Val::Int(0),
            Ty::Str => Val::Str(String::new()),
            Ty::Bool => Val::Bool(false),
        }
    }
}

// ---- Expressions ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StepKind {
    Key,
    Field,
    Row,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub key: Option<String>,
    pub field: Option<String>,
    pub kind: StepKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ord {
    Up,
    Down,
}

impl fmt::Display for Ord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ord::Up => write!(f, "up"),
            Ord::Down => write!(f, "down"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

impl fmt::Display for Bin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Bin::Add => write!(f, "+"),
            Bin::Sub => write!(f, "-"),
            Bin::Mul => write!(f, "*"),
            Bin::Div => write!(f, "/"),
            Bin::Mod => write!(f, "%"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Expr {
    Lit(Val),
    Cell(CellId),
    Field(String),
    Bin(Box<ExprBin>),
    Fn(Box<ExprFn>),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExprBin {
    pub op: Bin,
    pub l: Expr,
    pub r: Expr,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExprFn {
    pub fn_def: FnDef,
    pub of: Expr,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FnDef {
    pub kind: FnKind,
    pub field: Option<String>,
    pub dir: Ord,
    pub pred: Option<Pred>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FnKind {
    IdStr,
    Upper,
    ShowInt,
    ShowBool,
    ReadInt,
    Count,
    Project,
    Sort,
    Filter,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pred {
    pub field: String,
    pub to: Expr,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Path {
    pub root: CellId,
    pub steps: Vec<Step>,
}

// ---- Actions ----

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ActionData {
    Set(ActSet),
    Toggle(ActToggle),
    Incr(ActIncr),
    Append(ActAppend),
    Drop(ActDrop),
    Patch(ActPatch),
    Move(ActMove),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActSet {
    pub cell: CellId,
    pub to: Val,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActToggle {
    pub path: Path,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActIncr {
    pub cell: CellId,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActAppend {
    pub list: CellId,
    pub seq: CellId,
    pub fields: Vec<AField>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActDrop {
    pub list: CellId,
    pub key: Expr,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActPatch {
    pub path: Path,
    pub to: Val,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActMove {
    pub from: CellId,
    pub to: CellId,
    pub key: String,
    pub before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AField {
    pub name: String,
    pub from: Expr,
}

// ---- Roles ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Role {
    None,
    Head,
    Sub,
    Body,
    Note,
    Nav,
    Item,
    Media,
    Val,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Role::None => write!(f, "none"),
            Role::Head => write!(f, "head"),
            Role::Sub => write!(f, "sub"),
            Role::Body => write!(f, "body"),
            Role::Note => write!(f, "note"),
            Role::Nav => write!(f, "nav"),
            Role::Item => write!(f, "item"),
            Role::Media => write!(f, "media"),
            Role::Val => write!(f, "val"),
        }
    }
}

// ---- Slots ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Text,
    Label,
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Slot::Text => write!(f, "text"),
            Slot::Label => write!(f, "label"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Source {
    Cell(CellId),
    Field(String),
}

// ---- Nodes ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NodeKind {
    Stack,
    Text,
    Button,
    Input,
    Each,
    Img,
    Grid,
    Screen,
}

impl fmt::Display for NodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeKind::Stack => write!(f, "stack"),
            NodeKind::Text => write!(f, "text"),
            NodeKind::Button => write!(f, "button"),
            NodeKind::Input => write!(f, "input"),
            NodeKind::Each => write!(f, "each"),
            NodeKind::Img => write!(f, "img"),
            NodeKind::Grid => write!(f, "grid"),
            NodeKind::Screen => write!(f, "screen"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NodeKindData {
    Stack(NodeStack),
    Text(NodeText),
    Button(NodeButton),
    Input(NodeInput),
    Each(NodeEach),
    Img(NodeImg),
    Grid(NodeGrid),
    Screen(NodeScreen),
}

impl NodeKindData {
    pub fn stack(&self) -> Option<&NodeStack> {
        match self { NodeKindData::Stack(s) => Some(s), _ => None }
    }
    pub fn text(&self) -> Option<&NodeText> {
        match self { NodeKindData::Text(t) => Some(t), _ => None }
    }
    pub fn button(&self) -> Option<&NodeButton> {
        match self { NodeKindData::Button(b) => Some(b), _ => None }
    }
    pub fn input(&self) -> Option<&NodeInput> {
        match self { NodeKindData::Input(i) => Some(i), _ => None }
    }
    pub fn each(&self) -> Option<&NodeEach> {
        match self { NodeKindData::Each(e) => Some(e), _ => None }
    }
    pub fn img(&self) -> Option<&NodeImg> {
        match self { NodeKindData::Img(i) => Some(i), _ => None }
    }
    pub fn grid(&self) -> Option<&NodeGrid> {
        match self { NodeKindData::Grid(g) => Some(g), _ => None }
    }
    pub fn screen(&self) -> Option<&NodeScreen> {
        match self { NodeKindData::Screen(s) => Some(s), _ => None }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeStack {
    pub dir: Dir,
    pub gap: SpaceRank,
    pub kids: Vec<ChildEntry>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeText {
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeButton {
    pub label: String,
    pub act: ActionData,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeInput {
    pub cell: CellId,
    pub placeholder: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeEach {
    pub src: CellId,
    pub kids: Vec<ChildEntry>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeImg {
    pub src: String,
    pub alt: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeGrid {
    pub cols: Cols,
    pub gap: SpaceRank,
    pub kids: Vec<ChildEntry>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeScreen {
    pub at: CellId,
    pub kids: Vec<ChildEntry>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChildEntry {
    pub id: NodeId,
    pub pos: Option<String>,
    pub kind: NodeKind,
    pub kind_data: NodeKindData,
    pub style: Style,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub kind_data: NodeKindData,
    pub style: Style,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EdgeData {
    pub src: Source,
    pub fn_def: FnDef,
    pub dst: NodeId,
    pub slot: Slot,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cell {
    pub id: CellId,
    pub ty: Ty,
    pub init: Option<Val>,
    pub from: Option<Expr>,
}

/// App: the document — the interlingua.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct App {
    pub v: i64,
    pub cells: Vec<Cell>,
    pub edges: Vec<EdgeData>,
    pub root: Node,
    pub clock: Option<CellId>,
}

// ---- Gates / refusals ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Gate {
    Shape,
    Graph,
}

impl fmt::Display for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gate::Shape => write!(f, "G1:shape"),
            Gate::Graph => write!(f, "G2:graph"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Refusal {
    pub gate: Gate,
    pub path: String,
    pub msg: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}: {}", self.gate, self.path, self.msg)
    }
}

impl std::error::Error for Refusal {}

// ---- Style ----

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Style {
    pub bg: Option<Paint>,
    pub fg: Option<Paint>,
    pub border: Option<Border>,
    pub shadow: Option<Elev>,
    pub measure: Option<Measure>,
    pub align: Option<Align>,
    pub family: Option<Family>,
    pub weight: Option<Weight>,
    pub track: Option<Track>,
    pub motion: Option<Motion>,
    pub pad: Option<SpaceRank>,
    pub radius: Option<Radius>,
    pub step: Option<TypeStep>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            bg: None,
            fg: None,
            border: None,
            shadow: None,
            measure: None,
            align: None,
            family: None,
            weight: None,
            track: None,
            motion: None,
            pad: None,
            radius: None,
            step: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Border {
    pub w: Stroke,
    pub p: Paint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Paint {
    Role,
    Ink,
    Paper,
    Blue,
    Amber,
    Green,
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TypeStep {
    M2,
    M1,
    S0,
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    MonoM2,
    MonoM1,
    Mono0,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Radius {
    S,
    M,
    L,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Motion {
    Fast,
    Base,
    Slow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stroke {
    Hair,
    Thin,
    Thick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Elev {
    Soft,
    Mid,
    Deep,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Measure {
    Narrow,
    Text,
    Wide,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Family {
    Sans,
    Serif,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Weight {
    Light,
    Book,
    Med,
    Bold,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Track {
    Tight,
    Flat,
    Wide,
}
