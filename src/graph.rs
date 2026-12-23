/// With m = 2, one node in 65,536 gets this high. More layers would not help.
pub(crate) const HIGHEST_LEVEL: usize = 16;

/// The links, in flat arrays. A block is a length followed by that many neighbour ids and then
/// unused space. Every node has one block on the ground layer (layer 0) and one on each layer
/// up to its level.
pub(crate) struct Graph {
    m: usize,
    pub(crate) levels: Vec<u8>,
    pub(crate) ground: Vec<u32>,
    pub(crate) upper: Vec<u32>,
    /// Where the blocks of a node start in `upper`, counted in blocks.
    upper_start: Vec<u32>,
    entry: Option<u32>,
}

impl Graph {
    pub fn new(m: usize) -> Self {
        Graph { m, levels: vec![], ground: vec![], upper: vec![], upper_start: vec![], entry: None }
    }

    /// Puts a graph back together from its saved arrays. The caller has checked their lengths.
    pub fn from_parts(m: usize, levels: Vec<u8>, ground: Vec<u32>, upper: Vec<u32>, entry: Option<u32>) -> Self {
        let mut upper_start = Vec::with_capacity(levels.len());
        let mut blocks = 0;
        for &level in &levels {
            upper_start.push(blocks);
            blocks += u32::from(level);
        }
        Graph { m, levels, ground, upper, upper_start, entry }
    }

    pub fn reserve(&mut self, count: usize) {
        self.levels.reserve_exact(count);
        self.ground.reserve_exact(count * self.block(0));
        self.upper_start.reserve_exact(count);
    }

    /// The most links a node may have on a layer.
    pub fn capacity(&self, layer: usize) -> usize {
        if layer == 0 { 2 * self.m } else { self.m }
    }

    pub fn block(&self, layer: usize) -> usize {
        self.capacity(layer) + 1
    }

    pub fn entry(&self) -> Option<u32> {
        self.entry
    }

    pub fn set_entry(&mut self, node: u32) {
        self.entry = Some(node);
    }

    pub fn level(&self, node: u32) -> usize {
        usize::from(self.levels[node as usize])
    }

    /// Adds a node without links.
    pub fn add_node(&mut self, level: usize) {
        self.upper_start.push((self.upper.len() / self.block(1)) as u32);
        self.levels.push(level as u8);
        self.ground.resize(self.ground.len() + self.block(0), 0);
        self.upper.resize(self.upper.len() + level * self.block(1), 0);
    }

    fn start(&self, node: u32, layer: usize) -> usize {
        if layer == 0 {
            node as usize * self.block(0)
        } else {
            (self.upper_start[node as usize] as usize + layer - 1) * self.block(layer)
        }
    }

    #[inline]
    pub fn neighbours(&self, node: u32, layer: usize) -> &[u32] {
        let links = if layer == 0 { &self.ground } else { &self.upper };
        let start = self.start(node, layer);
        let length = links[start] as usize;
        &links[start + 1..start + 1 + length]
    }

    /// The length as written in the block. A damaged file can hold more than fits.
    pub fn stored_length(&self, node: u32, layer: usize) -> usize {
        let links = if layer == 0 { &self.ground } else { &self.upper };
        links[self.start(node, layer)] as usize
    }

    pub fn set_neighbours(&mut self, node: u32, layer: usize, neighbours: &[u32]) {
        assert!(neighbours.len() <= self.capacity(layer));
        let start = self.start(node, layer);
        let links = if layer == 0 { &mut self.ground } else { &mut self.upper };
        links[start] = neighbours.len() as u32;
        links[start + 1..start + 1 + neighbours.len()].copy_from_slice(neighbours);
    }

    pub fn bytes(&self) -> usize {
        self.levels.capacity() + 4 * (self.ground.capacity() + self.upper.capacity() + self.upper_start.capacity())
    }
}
