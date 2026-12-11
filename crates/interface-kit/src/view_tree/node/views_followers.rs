use std::rc::Rc;

use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::Node;
use crate::view_tree::views_seen::{FocusRequest, ViewsSeen};

impl<A: Clone + 'static> Node<A> {
    /// Whether it or a view inside it holds a leaf that follows the views.
    pub fn holds_views_follower(&self) -> bool {
        if self.holds.only_plain_views {
            return false;
        }
        self.views_follower().is_some() || self.children.iter().any(Self::holds_views_follower)
    }

    fn views_follower(&self) -> Option<&Rc<dyn Leaf<A>>> {
        self.leaf.as_ref().filter(|leaf| leaf.follows_views())
    }

    /// Tells every leaf that follows the views what the views describe and where the kit's focus is.
    pub fn tell_views_followers(&self, views: &ViewsSeen) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(leaf) = self.views_follower() {
            leaf.follow_views(views);
        }
        for child in &self.children {
            child.tell_views_followers(views);
        }
    }

    /// Takes the focus request of every leaf that follows the views, in tree order, onto `requests`.
    pub fn take_followers_focus_requests(&self, requests: &mut Vec<FocusRequest>) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(request) = self
            .views_follower()
            .and_then(|leaf| leaf.take_focus_request())
        {
            requests.push(request);
        }
        for child in &self.children {
            child.take_followers_focus_requests(requests);
        }
    }
}
