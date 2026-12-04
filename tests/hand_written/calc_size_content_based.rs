//! A `calc()` size that sizes the box from its content (`calc-size(auto, …)`, CSS Values 5): the tree says which
//! through `LayoutPartialTree::calc_is_content_based`. Such a size is no definite size: no percentage basis for the
//! box's children in the block axis, no specified size suggestion for a flex item's automatic minimum, no definite
//! flex basis. The values are Chrome 158's for the same markup (with `calc-size(auto, size / 2)` of a 100px content:
//! the host measures the size, so here the calc() is its result, 50px).
#[cfg(all(feature = "calc", feature = "flexbox", feature = "block_layout"))]
mod calc_size_content_based {
    use taffy::{
        Cache, CacheTree, CalcHandle, Layout, LayoutInput, LayoutOutput, Style, compute_block_layout,
        compute_cached_layout, compute_flexbox_layout, compute_leaf_layout, compute_root_layout, prelude::*,
    };

    /// A calc() value: `pct * basis + px`, which sizes the box from its content when `content_based`
    #[derive(Clone, Copy)]
    struct Calc {
        px: f32,
        pct: f32,
        content_based: bool,
    }

    enum Kind {
        Block,
        Flex,
        /// A leaf of the given width and height
        Leaf(f32, f32),
    }

    struct Node {
        kind: Kind,
        style: Style,
        children: Vec<usize>,
        cache: Cache,
        layout: Layout,
    }

    /// The nodes (the root first) and the calc() values their styles refer to by index
    #[derive(Default)]
    struct Tree {
        nodes: Vec<Node>,
        calcs: Vec<Calc>,
    }

    impl Tree {
        /// A calc() value: its handle is its index, shifted past Taffy's tag bits
        fn calc(&mut self, px: f32, pct: f32, content_based: bool) -> Dimension {
            self.calcs.push(Calc { px, pct, content_based });
            Dimension::calc(CalcHandle::from_bits((self.calcs.len() as u64) << 3))
        }

        fn calc_of(&self, val: CalcHandle) -> Calc {
            self.calcs[(val.to_bits() >> 3) as usize - 1]
        }

        fn add(&mut self, kind: Kind, style: Style, children: Vec<usize>) -> usize {
            self.nodes.push(Node { kind, style, children, cache: Cache::new(), layout: Layout::with_order(0) });
            self.nodes.len() - 1
        }

        fn leaf(&mut self, width: f32, height: f32) -> usize {
            self.add(Kind::Leaf(width, height), Style::default(), Vec::new())
        }

        /// Lays the tree out from its last node (the root) in a 500 x 300 viewport
        fn layout(&mut self) -> usize {
            let root = self.nodes.len() - 1;
            let viewport = Size { width: AvailableSpace::Definite(500.0), height: AvailableSpace::Definite(300.0) };
            compute_root_layout(self, NodeId::from(root), viewport);
            root
        }

        fn height(&self, n: usize) -> f32 {
            self.nodes[n].layout.size.height
        }

        fn width(&self, n: usize) -> f32 {
            self.nodes[n].layout.size.width
        }
    }

    fn resolve(calc: Calc, basis: f32) -> f32 {
        if calc.pct == 0.0 { calc.px } else { calc.pct * basis + calc.px }
    }

    fn height(h: Dimension) -> Style {
        Style { size: Size { width: auto(), height: h }, ..Default::default() }
    }

    fn block(style: Style) -> Style {
        Style { display: Display::Block, ..style }
    }

    fn column(style: Style) -> Style {
        Style { display: Display::Flex, flex_direction: FlexDirection::Column, ..style }
    }

    struct ChildIter<'a>(std::slice::Iter<'a, usize>);
    impl Iterator for ChildIter<'_> {
        type Item = NodeId;
        fn next(&mut self) -> Option<Self::Item> {
            self.0.next().map(|n| NodeId::from(*n))
        }
    }

    impl taffy::TraversePartialTree for Tree {
        type ChildIter<'a> = ChildIter<'a>;
        fn child_ids(&self, node_id: NodeId) -> Self::ChildIter<'_> {
            ChildIter(self.nodes[usize::from(node_id)].children.iter())
        }
        fn child_count(&self, node_id: NodeId) -> usize {
            self.nodes[usize::from(node_id)].children.len()
        }
        fn get_child_id(&self, node_id: NodeId, index: usize) -> NodeId {
            NodeId::from(self.nodes[usize::from(node_id)].children[index])
        }
    }

    impl taffy::LayoutPartialTree for Tree {
        type CoreContainerStyle<'a>
            = &'a Style
        where
            Self: 'a;
        type CustomIdent = String;

        fn get_core_container_style(&self, node_id: NodeId) -> Self::CoreContainerStyle<'_> {
            &self.nodes[usize::from(node_id)].style
        }
        fn set_unrounded_layout(&mut self, node_id: NodeId, layout: &Layout) {
            self.nodes[usize::from(node_id)].layout = *layout
        }
        fn resolve_calc_value(&self, val: CalcHandle, basis: f32) -> f32 {
            resolve(self.calc_of(val), basis)
        }
        fn calc_is_content_based(&self, val: CalcHandle) -> bool {
            self.calc_of(val).content_based
        }
        fn compute_child_layout(&mut self, node_id: NodeId, inputs: LayoutInput) -> LayoutOutput {
            compute_cached_layout(self, node_id, inputs, |tree, node_id, inputs| {
                match tree.nodes[usize::from(node_id)].kind {
                    Kind::Block => compute_block_layout(tree, node_id, inputs, None),
                    Kind::Flex => compute_flexbox_layout(tree, node_id, inputs),
                    Kind::Leaf(width, height) => {
                        let calcs = tree.calcs.clone();
                        let resolve_calc =
                            |val: CalcHandle, basis| resolve(calcs[(val.to_bits() >> 3) as usize - 1], basis);
                        compute_leaf_layout(
                            inputs,
                            &tree.nodes[usize::from(node_id)].style,
                            resolve_calc,
                            |known, _| Size {
                                width: known.width.unwrap_or(width),
                                height: known.height.unwrap_or(height),
                            },
                        )
                    }
                }
            })
        }
    }

    impl taffy::LayoutContainingBlock for Tree {
        type OofItemStyle<'a>
            = &'a Style
        where
            Self: 'a;
        fn get_oof_item_style(&self, node_id: NodeId) -> Self::OofItemStyle<'_> {
            &self.nodes[usize::from(node_id)].style
        }
        fn clear_hoisted_children(&mut self, _node_id: NodeId) {}
        fn add_hoisted_children(&mut self, _node_id: NodeId, _hoisted: &[NodeId]) {}
    }

    impl CacheTree for Tree {
        fn cache_get(&self, node_id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
            self.nodes[usize::from(node_id)].cache.get(inputs)
        }
        fn cache_store(&mut self, node_id: NodeId, inputs: &LayoutInput, layout_output: LayoutOutput) {
            self.nodes[usize::from(node_id)].cache.store(inputs, layout_output)
        }
        fn cache_clear(&mut self, node_id: NodeId) {
            self.nodes[usize::from(node_id)].cache.clear();
        }
    }

    impl taffy::LayoutBlockContainer for Tree {
        type BlockContainerStyle<'a>
            = &'a Style
        where
            Self: 'a;
        type BlockItemStyle<'a>
            = &'a Style
        where
            Self: 'a;
        fn get_block_container_style(&self, node_id: NodeId) -> Self::BlockContainerStyle<'_> {
            &self.nodes[usize::from(node_id)].style
        }
        fn get_block_child_style(&self, child_node_id: NodeId) -> Self::BlockItemStyle<'_> {
            &self.nodes[usize::from(child_node_id)].style
        }
    }

    impl taffy::LayoutFlexboxContainer for Tree {
        type FlexboxContainerStyle<'a>
            = &'a Style
        where
            Self: 'a;
        type FlexboxItemStyle<'a>
            = &'a Style
        where
            Self: 'a;
        fn get_flexbox_container_style(&self, node_id: NodeId) -> Self::FlexboxContainerStyle<'_> {
            &self.nodes[usize::from(node_id)].style
        }
        fn get_flexbox_child_style(&self, child_node_id: NodeId) -> Self::FlexboxItemStyle<'_> {
            &self.nodes[usize::from(child_node_id)].style
        }
    }

    /// `<box style="height: H"><q style="height: 50%"><leaf 100></q></box>` inside `wrap` (outermost last), in a
    /// block root: the heights of the box and of `q`.
    fn percentage_in(content_based: bool, wrap: &[(Kind, Style)]) -> (f32, f32) {
        let mut t = Tree::default();
        let leaf = t.leaf(10.0, 100.0);
        let q = t.add(Kind::Block, block(height(percent(0.5))), vec![leaf]);
        let h = t.calc(50.0, 0.0, content_based);
        let b = t.add(
            Kind::Block,
            block(Style { min_size: Size { width: auto(), height: length(0.0) }, ..height(h) }),
            vec![q],
        );
        let mut inner = b;
        for (kind, style) in wrap {
            let kind = match kind {
                Kind::Block => Kind::Block,
                _ => Kind::Flex,
            };
            inner = t.add(kind, style.clone(), vec![inner]);
        }
        t.add(Kind::Block, block(Style::default()), vec![inner]);
        t.layout();
        (t.height(b), t.height(q))
    }

    /// A block box whose height sizes it from its content is no percentage basis for its children, in a parent with
    /// or without a height (Chrome: 50 and 100); with a calc() that isn't content-based (`calc-size(stretch, …)`, a
    /// length) it is one (25).
    #[test]
    fn block_content_based_height_is_no_percentage_basis() {
        let auto_parent = [(Kind::Block, block(Style::default()))];
        let definite_parent = [(Kind::Block, block(height(length(300.0))))];
        assert_eq!(percentage_in(true, &auto_parent), (50.0, 100.0));
        assert_eq!(percentage_in(true, &definite_parent), (50.0, 100.0));
        assert_eq!(percentage_in(false, &definite_parent), (50.0, 25.0));
    }

    /// The same box as a flex item: its post-flex size in a column of a definite height is definite (Chrome: 25); in
    /// a column without one it is not (100).
    #[test]
    fn flex_item_content_based_height_in_a_column() {
        assert_eq!(percentage_in(true, &[(Kind::Flex, column(height(length(300.0))))]), (50.0, 25.0));
        assert_eq!(
            percentage_in(true, &[(Kind::Flex, column(Style::default())), (Kind::Block, block(Style::default()))]),
            (50.0, 100.0)
        );
    }

    /// The same box as an item of a flex row aligned to the start: its cross size is not definite (Chrome: 100);
    /// stretched it would be, as `auto` is.
    #[test]
    fn flex_item_content_based_cross_size_in_a_row() {
        let row = Style {
            display: Display::Flex,
            align_items: AlignItems::FLEX_START,
            size: Size { width: auto(), height: length(300.0) },
            ..Default::default()
        };
        assert_eq!(percentage_in(true, &[(Kind::Flex, row.clone())]), (50.0, 100.0));
        assert_eq!(percentage_in(false, &[(Kind::Flex, row)]), (50.0, 25.0));
    }

    /// A flex container whose own height sizes it from its content is no percentage basis either (Chrome: 100).
    #[test]
    fn flex_container_content_based_height_is_no_percentage_basis() {
        let mut t = Tree::default();
        let leaf = t.leaf(10.0, 100.0);
        let q = t.add(Kind::Block, block(height(percent(0.5))), vec![leaf]);
        let h = t.calc(50.0, 0.0, true);
        let c = t.add(
            Kind::Flex,
            column(Style { min_size: Size { width: auto(), height: length(0.0) }, ..height(h) }),
            vec![q],
        );
        let wrapper = t.add(Kind::Block, block(height(length(300.0))), vec![c]);
        t.add(Kind::Block, block(Style::default()), vec![wrapper]);
        t.layout();
        assert_eq!((t.height(c), t.height(q)), (50.0, 100.0));
    }

    /// A flex item whose main size sizes it from its content has no specified size suggestion: its automatic minimum
    /// is its content (Chrome: 100 in a column with or without a height, 50 with `min-height: 0`, 50 for a length; in
    /// a row the width, 100).
    #[test]
    fn flex_item_content_based_main_size_has_no_specified_size_suggestion() {
        let item = |content_based: bool, min_zero: bool, container: Style| {
            let mut t = Tree::default();
            let leaf = t.leaf(10.0, 100.0);
            let h = t.calc(50.0, 0.0, content_based);
            let min = if min_zero { length(0.0) } else { auto() };
            let item = t.add(
                Kind::Block,
                block(Style { min_size: Size { width: auto(), height: min }, ..height(h) }),
                vec![leaf],
            );
            let c = t.add(Kind::Flex, container, vec![item]);
            t.add(Kind::Block, block(Style::default()), vec![c]);
            t.layout();
            t.height(item)
        };
        assert_eq!(item(true, false, column(Style::default())), 100.0);
        assert_eq!(item(true, false, column(height(length(300.0)))), 100.0);
        assert_eq!(item(true, true, column(Style::default())), 50.0);
        assert_eq!(item(false, false, column(Style::default())), 50.0);

        let mut t = Tree::default();
        let leaf = t.leaf(100.0, 10.0);
        let w = t.calc(50.0, 0.0, true);
        let item = t.add(
            Kind::Block,
            block(Style { size: Size { width: w, height: auto() }, ..Default::default() }),
            vec![leaf],
        );
        let row = t.add(
            Kind::Flex,
            Style { display: Display::Flex, size: Size { width: auto(), height: length(30.0) }, ..Default::default() },
            vec![item],
        );
        t.add(Kind::Block, block(Style::default()), vec![row]);
        t.layout();
        assert_eq!(t.width(item), 100.0);
    }
}
